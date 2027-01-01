use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use super::components as unity_part;
use super::hierarchy::{Component, Hierarchy, RawNode};
use super::scripts::{self, EventCall};
use crate::animation::{ANIMATOR, animator};
use crate::draw::{AudioSource, PARTICLE_SYSTEM};
use crate::model::{
    AnimationType, AreaSpawner, Call, CallAction, CodeAnimation, DelayedSpawn, Destructible, EffectId, Explosion,
    Faces, Impact, LavaFlow, Node, NodeId, Part, PathMover, Shake, ShakeOnImpact, Snake, Spawn, SpawnObject,
    StateAnimation, Synced, Tree,
};
use crate::unity::{FormatError, GameFiles, LocalPointer, Pointer, Reader, Result, fail};

pub struct TreeReader<'a> {
    pub files: &'a GameFiles,
    pub spawnables: &'a HashMap<String, u16>,
    pub ignored: BTreeSet<String>,
    pub effects: Vec<Tree>,
    pub effect_prefabs: Vec<Pointer>,
    pub effect_ids: HashMap<(Rc<str>, i64), Option<EffectId>>,
    pub keep_all: bool,
}

impl<'a> TreeReader<'a> {
    pub fn new(files: &'a GameFiles, spawnables: &'a HashMap<String, u16>) -> Self {
        Self {
            files,
            spawnables,
            ignored: BTreeSet::new(),
            effects: vec![],
            effect_prefabs: vec![],
            effect_ids: HashMap::new(),
            keep_all: false,
        }
    }

    pub fn tree(&mut self, name: &str, hierarchy: &Hierarchy) -> Result<Tree> {
        Ok(self.tree_and_places(name, hierarchy)?.0)
    }

    pub fn tree_and_places(&mut self, name: &str, hierarchy: &Hierarchy) -> Result<(Tree, Vec<NodeId>)> {
        let expanded = hierarchy.with_references(self.files)?;
        let hierarchy = &expanded;
        let mut nodes = Vec::with_capacity(hierarchy.nodes.len());
        for raw in &hierarchy.nodes {
            let (mut parts, mut file_orders) = (Vec::new(), Vec::new());
            for component in &raw.components {
                let found = self.parts(hierarchy, component).map_err(|error| {
                    let what = component.script.as_deref().unwrap_or("component");
                    FormatError(format!("{name}: {what} (class {}) on {}: {error}", component.class, raw.object.name))
                })?;
                file_orders.resize(parts.len() + found.len(), component.at.path);
                parts.extend(found);
            }
            for part in &mut parts {
                if let Part::Destructible(piece) = part {
                    piece.middle = self.middle_of_looks(raw)?;
                }
            }
            nodes.push(Node {
                name: raw.object.name.clone(),
                parent: raw.parent.map(|parent| parent as NodeId),
                active: raw.object.active,
                layer: raw.object.layer,
                position: raw.transform.position,
                rotation: raw.transform.rotation,
                scale: raw.transform.scale,
                parts,
                file_orders,
            });
        }
        let (nodes, places) = if self.keep_all {
            let places = (0..nodes.len()).map(|place| place as NodeId).collect();
            (nodes, places)
        } else {
            prune(nodes)
        };
        Ok((Tree { name: name.to_owned(), nodes }, places))
    }

    fn middle_of_looks(&self, raw: &RawNode) -> Result<[f32; 3]> {
        const MESH_FILTER: i32 = 33;
        let Some(filter) = raw.components.iter().find(|component| component.class == MESH_FILTER) else {
            return Ok([0.0; 3]);
        };
        let mut data = filter.at.read()?;
        data.pointer()?;
        let mesh = self.files.follow(&filter.at, data.pointer()?)?;
        mesh.map_or(Ok([0.0; 3]), |mesh| super::mesh::middle(&mesh))
    }

    fn parts(&mut self, hierarchy: &Hierarchy, component: &Component) -> Result<Vec<Part>> {
        let at = &component.at;
        let joint = |raw: unity_part::RawJoint| -> Result<Part> {
            let connected = hierarchy.owner(self.files, at, raw.connected)?.map(|node| node as NodeId);
            Ok(Part::Joint(crate::model::Joint { connected, ..raw.joint }))
        };
        Ok(vec![match component.class {
            unity_part::BODY => Part::Body(unity_part::body(at)?),
            unity_part::BOX_COLLIDER
            | unity_part::SPHERE_COLLIDER
            | unity_part::CAPSULE_COLLIDER
            | unity_part::MESH_COLLIDER => Part::Collider(unity_part::collider(self.files, at, component.class)?),
            unity_part::CONFIGURABLE_JOINT => joint(unity_part::configurable_joint(at)?)?,
            unity_part::CHARACTER_JOINT => joint(unity_part::character_joint(at)?)?,
            unity_part::CONSTANT_FORCE => {
                return Ok(unity_part::constant_force(at.read()?)?.map(Part::ConstantForce).into_iter().collect());
            }
            unity_part::BEHAVIOUR => {
                let Some(script) = component.script.clone() else { return Ok(vec![]) };
                return self.script_parts(hierarchy, at, &script);
            }
            ANIMATOR => return animator(self.files, hierarchy, at),
            _ => return Ok(vec![]),
        }])
    }

    fn script_parts(&mut self, hierarchy: &Hierarchy, at: &Pointer, script: &str) -> Result<Vec<Part>> {
        let (enabled, mut data) = scripts::open(at.read()?)?;
        let part = match script {
            "ObjectSpawner" | "SpawnObjectInRandomRange" | "SnakeSpawner" | "SpawnObjectAfterDelay" => {
                self.spawner(at, &mut data, script)?
            }
            "IgnorePlayerWhenOffScreen" => Some(Part::HiddenBelowScreen),
            _ => match standalone_part(&mut data, script)? {
                Some(part) => Some(part),
                None => self.linked_part(hierarchy, at, &mut data, script)?,
            },
        };
        let Some(mut part) = part else { return Ok(vec![]) };
        data.finish()?;
        if let Part::TimeEvent { enabled: runs, .. } = &mut part {
            *runs = enabled;
        } else if !enabled {
            return Ok(vec![]);
        }
        Ok(vec![part])
    }

    fn has_a_speaker(&self, hierarchy: &Hierarchy, at: &Pointer) -> Result<bool> {
        let node = hierarchy.node_of(at).map(|node| &hierarchy.nodes[node]);
        Ok(node.map(|node| AudioSource::of(self.files, node)).transpose()?.flatten().is_some())
    }

    fn destructible(&mut self, hierarchy: &Hierarchy, at: &Pointer, data: &mut Reader) -> Result<Part> {
        let base = synced(data)?;
        let threshold = data.f32()?;
        data.pointer()?;
        let (simple, event) = (data.script_bool()?, data.script_bool()?);
        let calls = scripts::event(data)?;
        let audio = hierarchy.owner(self.files, at, data.pointer()?)?;
        Ok(Part::Destructible(Destructible {
            index: base.index,
            allow_force_from_client: base.allow_force_from_client,
            threshold,
            simple,
            event,
            middle: [0.0; 3],
            calls: self.calls(hierarchy, at, calls)?,
            ice_destruction_audio: audio.map(|node| node as NodeId),
        }))
    }

    fn linked_part(
        &mut self,
        hierarchy: &Hierarchy,
        at: &Pointer,
        data: &mut Reader,
        script: &str,
    ) -> Result<Option<Part>> {
        Ok(Some(match script {
            "DestructiblePiece" => self.destructible(hierarchy, at, data)?,
            "CollisionEvent" => {
                let calls = scripts::event(data)?;
                let ignore_seconds = data.f32()?;
                let accepts = scripts::accepts(data.i32()?)?;
                Part::CollisionEvent { calls: self.calls(hierarchy, at, calls)?, ignore_seconds, accepts }
            }
            "TimeEvent" => {
                let seconds = data.f32()?;
                let calls = scripts::event(data)?;
                let repeat = data.script_bool()?;
                let disable_after = data.f32()?;
                let once = data.script_bool()?;
                let calls = self.calls(hierarchy, at, calls)?;
                let disable_after = disable_after.min(f32::MAX);
                Part::TimeEvent { seconds, calls, repeat, disable_after, once, enabled: true }
            }
            "AnyInputEvent" => {
                let calls = scripts::event(data)?;
                Part::AnyInputEvent { calls: self.calls(hierarchy, at, calls)? }
            }
            "OutOfBoundsEvent" => {
                let calls = scripts::event(data)?;
                let calls = self.calls(hierarchy, at, calls)?;
                Part::OutOfBoundsEvent { calls, min: data.floats()?, max: data.floats()? }
            }
            "CodeAnimation" => self.code_animation(hierarchy, at, data)?,
            "MoveAlongPathUsingForce" => self.path_mover(hierarchy, at, data)?,
            "SnakeAI" => self.snake(hierarchy, at, data)?,
            "ProjectileCollision" => self.impact(hierarchy, at, data)?,
            "SpawnStickyObject" => {
                let object = data.pointer()?;
                let Some(makes) = self.effect(at, object)? else { return Ok(None) };
                Part::SpawnStickyObject { sticky_object: makes }
            }
            "SpawnObject" => {
                let object = data.pointer()?;
                let can_only_be_called_once = data.script_bool()?;
                let (identity_rotation, mirror_layers) = (data.script_bool()?, data.script_bool()?);
                let obj = self.effect(at, object)?;
                Part::SpawnObject(SpawnObject { obj, can_only_be_called_once, identity_rotation, mirror_layers })
            }
            "ShakeOnImpact" => {
                let ignore_rigidbodies = data.script_bool()?;
                let [amount, threshold] = data.floats()?;
                let clips = data.list(Reader::pointer)?.len() as i32;
                let has_a_speaker = !data.pointer()?.is_null() || self.has_a_speaker(hierarchy, at)?;
                let (scale_with_impact, impact_clips) = (data.script_bool()?, if has_a_speaker { clips } else { 0 });
                Part::ShakeOnImpact(ShakeOnImpact {
                    ignore_rigidbodies,
                    amount,
                    threshold,
                    scale_with_impact,
                    impact_clips,
                })
            }
            "LaserRaycast" => {
                data.u32()?;
                let seconds = data.f32()?;
                data.list(Reader::pointer)?;
                data.list(Reader::i32)?;
                let explosion = data.pointer()?;
                let [damage, _, shake] = data.floats()?;
                data.pointer()?;
                let node = |target| -> Result<NodeId> {
                    let found = hierarchy.owner(self.files, at, target)?;
                    found.map_or_else(|| fail("a beam misses one of its ends"), |node| Ok(node as NodeId))
                };
                let explosion = node(explosion)?;
                Part::Beam {
                    seconds,
                    from: node(data.pointer()?)?,
                    to: node(data.pointer()?)?,
                    explosion,
                    damage,
                    shake,
                }
            }
            "ParticleTrigger" => {
                let particles = hierarchy.owner(self.files, at, data.pointer()?)?.map(|node| node as NodeId);
                let (multiplier, cap) = (data.f32()?, data.u32()? as i32);
                let clips = data.list(Reader::pointer)?.len() as i32;
                Part::ParticleTrigger { particles, multiplier, cap, clips }
            }
            "LavaFlow" => self.lava_flow(hierarchy, at, data)?,
            "EnableObjectsPerPlayer" => {
                let mut nodes = Vec::new();
                for object in data.list(Reader::pointer)? {
                    nodes.extend(hierarchy.owner(self.files, at, object)?.map(|node| node as NodeId));
                }
                Part::RandomObjects { nodes }
            }
            _ => return self.part_for_another_node(hierarchy, at, data, script),
        }))
    }

    fn part_for_another_node(
        &mut self,
        hierarchy: &Hierarchy,
        at: &Pointer,
        data: &mut Reader,
        script: &str,
    ) -> Result<Option<Part>> {
        let owner = |target| hierarchy.owner(self.files, at, target).map(|node| node.map(|node| node as NodeId));
        Ok(match script {
            "HostLeverHandler" => {
                let lever = owner(data.pointer()?)?;
                let is_on = data.script_bool()?;
                lever.map(|lever| Part::HostLever { lever, is_on })
            }
            "EnableAfterFrame" => owner(data.pointer()?)?.map(|node| Part::EnablesAfterFrame { node }),
            "EnableObject" => {
                let seconds = data.f32()?;
                owner(data.pointer()?)?.map(|node| Part::Enables { node, seconds })
            }
            "WobbleRotation" => {
                let told = owner(data.pointer()?)?;
                let rotation_amount = data.f32()?;
                let save_start_value = data.script_bool()?;
                let speed = data.f32()?;
                let wobble = told.or_else(|| wobble_beside(hierarchy, at).map(|node| node as NodeId));
                wobble.map(|wobble| Part::WobbleRotation { wobble, rotation_amount, save_start_value, speed })
            }
            "SetPositionByRayCast" => owner(data.pointer()?)?.map(|node| Part::SetPositionByRayCast { target: node }),
            "BlinkObject" => {
                let node = owner(data.pointer()?)?;
                let [on_seconds, off_seconds] = data.floats()?;
                node.map(|node| Part::Blinks { node, on_seconds, off_seconds })
            }
            "CountDown" => {
                let mut shown = Vec::new();
                for _ in 0..4 {
                    shown.extend(owner(data.pointer()?)?);
                }
                let seconds_each = data.f32()?;
                shown.try_into().ok().map(|shows| Part::CountsDown { shows, seconds_each })
            }
            "FollowTransform" => {
                let target = data.pointer()?;
                let node = owner(target)?;
                let sets_local_place = data.script_bool()?;
                let (lowest, highest, multiplier) = (data.floats()?, data.floats()?, data.f32()?);
                node.map(|node| Part::Follows { node, sets_local_place, lowest, highest, multiplier })
            }
            "BossTimer" => {
                let weapon = owner(data.pointer()?)?;
                let phase_ring = owner(data.pointer()?)?;
                let text = owner(data.pointer()?)?;
                let count = owner(data.pointer()?)?;
                Some(Part::BossTimer { weapon, phase_ring, text, count })
            }
            other => {
                self.ignored.insert(other.to_owned());
                None
            }
        })
    }

    fn lava_flow(&self, hierarchy: &Hierarchy, at: &Pointer, data: &mut Reader) -> Result<Part> {
        let node = |target| -> Result<NodeId> {
            let found = hierarchy.owner(self.files, at, target)?;
            found.map_or_else(|| fail("a lava flow misses one of its parts"), |node| Ok(node as NodeId))
        };
        let [_counter, target, _speed] = data.floats()?;
        let burning = node(data.pointer()?)?;
        data.floats::<2>()?;
        let (start, end) = (node(data.pointer()?)?, node(data.pointer()?)?);
        data.f32()?;
        let source = node(data.pointer()?)?;
        let always_on = data.script_bool()?;
        Ok(Part::LavaFlow(LavaFlow { target, always_on, burning, start, end, source }))
    }

    fn spawner(&mut self, at: &Pointer, data: &mut Reader, script: &str) -> Result<Option<Part>> {
        Ok(Some(match script {
            "ObjectSpawner" => {
                let object = data.pointer()?;
                let [start_delay, rate, random] = data.floats()?;
                let limit = data.i32()?;
                let sync_position = data.script_bool()?;
                let Some(spawnable) = self.spawnable(at, object)? else { return Ok(None) };
                Part::ObjectSpawner { spawnable, start_delay, rate, random, limit, sync_position }
            }
            "SpawnObjectInRandomRange" => {
                let object = data.pointer()?;
                let (center, spread) = (data.floats()?, data.floats()?);
                let [cooldown, random_cooldown] = data.floats()?;
                let turns = data.script_bool()?;
                let at_node = data.script_bool()?;
                let removed_off_screen = data.script_bool()?;
                let sync_position = data.script_bool()?;
                let always = data.script_bool()?;
                let Some(spawnable) = self.spawnable(at, object)? else { return Ok(None) };
                Part::AreaSpawner(AreaSpawner {
                    spawnable,
                    center,
                    spread,
                    cooldown,
                    random_cooldown,
                    at_node,
                    turns,
                    removed_off_screen,
                    always,
                    sync_position,
                })
            }
            "SnakeSpawner" => {
                let raw = data.list(|data| Ok((data.pointer()?, data.floats()?, data.floats()?)))?;
                let mut spawns = Vec::new();
                for (object, rotation, position) in raw {
                    if let Some(spawnable) = self.spawnable(at, object)? {
                        spawns.push(Spawn { spawnable, rotation, position });
                    }
                }
                Part::SnakeSpawner { spawns }
            }
            "SpawnObjectAfterDelay" => {
                let object = data.pointer()?;
                let seconds = data.f32()?;
                let removes_self = data.script_bool()?;
                let turned: Option<[f32; 3]> =
                    Some(data.floats()?).filter(|turned: &[f32; 3]| turned.iter().any(|part| part.abs() > 0.0));
                let turned = if data.script_bool()? { Some([0.0; 3]) } else { turned };
                data.pointer()?;
                let waits_for_start = data.script_bool()?;
                let makes = self.effect(at, object)?;
                Part::DelayedSpawn(DelayedSpawn { seconds, removes_self, waits_for_start, turned, makes })
            }
            other => return fail(format!("{other} spawns nothing")),
        }))
    }

    fn code_animation(&mut self, hierarchy: &Hierarchy, at: &Pointer, data: &mut Reader) -> Result<Part> {
        let animates = scripts::animated(data.i32()?, AnimationType::Scale, AnimationType::Position)?;
        let looping = data.script_bool()?;
        let play_on_awake = data.script_bool()?;
        let disables_object = data.script_bool()?;
        let in_real_time = data.script_bool()?;
        let axes = scripts::axes(data)?;
        let curve = scripts::curve(data)?;
        let [duration, random_duration, multiplier, first_delay] = data.floats()?;
        let loops = data.i32()?;
        let calls = scripts::event(data)?;
        let synced = data.script_bool()?;
        Ok(Part::CodeAnimation(CodeAnimation {
            animates,
            looping,
            play_on_awake,
            disables_object,
            in_real_time,
            axes,
            curve,
            duration,
            random_duration,
            multiplier,
            first_delay,
            loops,
            on_end: self.calls(hierarchy, at, calls)?,
            synced,
        }))
    }

    fn path_mover(&self, hierarchy: &Hierarchy, at: &Pointer, data: &mut Reader) -> Result<Part> {
        let send_rate = data.f32()?;
        let (can_play, auto) = (data.script_bool()?, data.script_bool()?);
        let [force, change_delay, speed_up_seconds] = data.floats()?;
        let mut targets = Vec::new();
        for target in data.list(Reader::pointer)? {
            targets.extend(hierarchy.owner(self.files, at, target)?.map(|node| node as NodeId));
        }
        let positions = data.list(Reader::floats)?;
        let force_multipliers = data.list(Reader::f32)?;
        let start_delay = data.f32()?;
        Ok(Part::PathMover(PathMover {
            can_play,
            auto,
            force,
            change_delay,
            speed_up_seconds,
            targets,
            positions,
            force_multipliers,
            start_delay,
            send_rate,
        }))
    }

    fn snake(&self, hierarchy: &Hierarchy, at: &Pointer, data: &mut Reader) -> Result<Part> {
        let owner = |target| hierarchy.owner(self.files, at, target).map(|node| node.map(|node| node as NodeId));
        let head = owner(data.pointer()?)?;
        let segments = data.list(Reader::pointer)?.into_iter().map(owner).collect::<Result<Vec<_>>>()?;
        let [speed, gravity, pull, pull_down, reach, bite, sight] = data.floats()?;
        Ok(Part::Snake(Snake {
            head,
            segments: segments.into_iter().flatten().collect(),
            speed,
            gravity,
            reach,
            sight,
            pull,
            pull_down,
            bite,
        }))
    }

    fn impact(&mut self, hierarchy: &Hierarchy, at: &Pointer, data: &mut Reader) -> Result<Part> {
        data.floats::<4>()?;
        data.script_bool()?;
        data.list(Reader::pointer)?;
        data.list(Reader::pointer)?;
        data.string()?;
        let seconds = data.f32()?;
        let removed_after = seconds.is_finite().then_some(seconds);
        data.pointer()?;
        let along_the_normal = data.script_bool()?;
        let spawns = data.pointer()?;
        let calls = scripts::event(data)?;
        let never_stops = data.script_bool()?;
        let faces = match (data.script_bool()?, along_the_normal) {
            (true, _) => Faces::Nowhere,
            (false, true) => Faces::AwayFromTheWall,
            (false, false) => Faces::AsItFlew,
        };
        skip_flags(data, 2)?;
        let calls = self.calls(hierarchy, at, calls)?;
        Ok(Part::Impact(Impact { never_stops, removed_after, makes: self.effect(at, spawns)?, calls, faces }))
    }

    fn effect(&mut self, at: &Pointer, object: LocalPointer) -> Result<Option<EffectId>> {
        let Some(object) = self.files.follow(at, object)? else { return Ok(None) };
        let key = object.key();
        if let Some(known) = self.effect_ids.get(&key) {
            return Ok(*known);
        }
        self.effect_ids.insert(key.clone(), None);
        let hierarchy = Hierarchy::prefab(self.files, &object)?;
        let tree = self.tree(&hierarchy.nodes[0].object.name, &hierarchy)?;
        let id = self.effects.len() as EffectId;
        self.effects.push(tree);
        self.effect_prefabs.push(object);
        self.effect_ids.insert(key, Some(id));
        Ok(Some(id))
    }

    fn spawnable(&mut self, at: &Pointer, object: LocalPointer) -> Result<Option<u16>> {
        let Some(object) = self.files.follow(at, object)? else { return Ok(None) };
        let name = unity_part::game_object(object.read()?)?.name;
        let index = self.spawnables.get(&name).copied();
        if index.is_none() {
            self.ignored.insert(format!("spawning {name}"));
        }
        Ok(index)
    }

    fn place_among_its_kind(node: &RawNode, script: &str, target: Option<&Pointer>) -> Result<Option<usize>> {
        let mut place = 0;
        for own in node.components.iter().filter(|own| own.script.as_deref() == Some(script)) {
            if target.is_some_and(|target| target.key() == own.at.key()) {
                return Ok(Some(place));
            }
            place += usize::from(scripts::open(own.at.read()?)?.0);
        }
        Ok(None)
    }

    fn calls(&mut self, hierarchy: &Hierarchy, at: &Pointer, calls: Vec<EventCall>) -> Result<Vec<Call>> {
        let mut found = Vec::new();
        for call in calls {
            let target = self.files.follow(at, call.target)?;
            let script = target.as_ref().and_then(|target| self.files.script_name(target));
            if let Some(node) = hierarchy.node_of(at).filter(|_| script.as_deref() == Some("MusicHandler")) {
                found.push(Call { node: node as NodeId, action: CallAction::StartMusic });
                continue;
            }
            let Some(node) = hierarchy.owner(self.files, at, call.target)? else { continue };
            let on = call.flag;
            let is_target = |own: &&Component| target.as_ref().is_some_and(|target| target.key() == own.at.key());
            let class = hierarchy.nodes[node].components.iter().find(is_target).map(|own| own.class);
            let action = match (script.as_deref(), call.method.as_str()) {
                (None, "Play") if class == Some(PARTICLE_SYSTEM) => CallAction::PlayParticles,
                (None, "Stop") if class == Some(PARTICLE_SYSTEM) => CallAction::StopParticles,
                (None, "SetActive") => CallAction::SetActive { on },
                (None, "PlayOneShot") => CallAction::PlayOneShot { clip: call.object.path },
                (None, "set_isKinematic") => CallAction::SetKinematic { on },
                (None, "set_enabled") => CallAction::EnableCollider { on },
                (Some("CodeAnimation"), "Play") => CallAction::PlayAnimation,
                (Some("FallingRock"), "Go") => CallAction::RockGo,
                (Some("FallingRock"), "Fall") => CallAction::RockFall,
                (Some("CodeStateAnimation"), "Switch") => CallAction::SwitchState,
                (Some("SpawnObjectAfterDelay"), "StartCounting") => CallAction::StartCounting,
                (Some("CountDown"), "Countdown") => CallAction::CountDown,
                (Some("SpawnObjectAfterDelay"), "Spawn") => CallAction::Spawn,
                (Some("SpawnObject"), "GO") => CallAction::SpawnObject,
                (Some("Explosion"), "Explode") => CallAction::Explode {
                    which: Self::place_among_its_kind(&hierarchy.nodes[node], "Explosion", target.as_ref())?,
                },
                (Some("DestroyObject"), "GO") => CallAction::Destroy,
                (Some("PlayMoveAnimations"), "GO") => CallAction::PlayMoves,
                (Some("DamageEvent"), "GO") => CallAction::DamageEvent,
                (Some("ForceEvent"), "GO") => CallAction::ForceEvent,
                (Some("AddShake"), "Shake") => CallAction::Shake {
                    which: Self::place_among_its_kind(&hierarchy.nodes[node], "AddShake", target.as_ref())?,
                },
                (Some("KIllAllOutOfRange"), "GO") => CallAction::KillAllOutOfRange,
                (Some("TimeEvent"), "Go") => CallAction::FireTimeEvent,
                (Some("TimeEvent"), "Stop") => CallAction::StopTimeEvent,
                (Some("TimeEvent"), "StopAndHide") => CallAction::StopAndHideTimeEvent,
                (script, method) => {
                    self.ignored.insert(format!("calling {}.{method}", script.unwrap_or("engine")));
                    continue;
                }
            };
            found.push(Call { node: node as NodeId, action });
        }
        Ok(found)
    }
}

fn standalone_part(data: &mut Reader, script: &str) -> Result<Option<Part>> {
    Ok(Some(match script {
        "NetworkSyncableObject" => Part::Synced(synced(data)?),
        "DontEnableRig" => Part::StaysKinematic,
        "Billboard" => Part::FacesTheCamera,
        "OrigoMeBro" => Part::PlacedByTheCamera,
        "DisableIfPlayed" => Part::DisableIfPlayed,
        "DestructionGroup" => Part::GathersWhatIsBelow,
        "Prop" => {
            data.pointer()?;
            Part::Prop
        }
        "SetRigidbodySettings" => Part::MaxAngularVelocity { radians_per_second: data.f32()? },
        "FallingRock" => Part::FallingRock,
        "KillingFloor" => Part::KillingFloor,
        "TreadMill" => Part::Treadmill,
        "LookAtVelocity" => Part::TurnsIntoItsMotion,
        "HelpUp" => Part::LiftsMoreWhenRising,
        "InitWeaponPickUpOnAwake" => Part::InitWeaponPickUpOnAwake,
        "CodeStateAnimation" => state_animation(data)?,
        "Spin" => {
            let degrees_per_second = data.floats()?;
            let curve = scripts::curve(data)?;
            let [start_seconds, delay] = data.floats()?;
            skip_flags(data, 2)?;
            Part::Spin { degrees_per_second, start_seconds, delay, curve }
        }
        "GhostPlatform" => {
            let send_rate = data.f32()?;
            data.pointer()?;
            data.pointer()?;
            let [on_seconds, off_seconds, start_after] = data.floats()?;
            let start_on = data.script_bool()?;
            Part::GhostPlatform { on_seconds, off_seconds, start_after, start_on, send_rate }
        }
        "PillarHandler" => {
            let [send_rate, value, value_cap] = data.floats()?;
            let is_stood_on = data.script_bool()?;
            Part::Pillar { value, value_cap, is_stood_on, multiplier: data.f32()?, send_rate }
        }
        "RandomPitch" => {
            let [min, max] = data.floats()?;
            Part::RandomPitch { min, max }
        }
        "RandomValue" => {
            let [_, min, max] = data.floats()?;
            Part::RandomValue { min, max }
        }
        "Explosion" => Part::Explosion(explosion(data)?),
        "BlackHole" => {
            data.pointer()?;
            data.pointer()?;
            Part::BlackHole
        }
        "AddForce" => Part::LaunchForce { velocity: data.f32()?, whole_tree: false, own_forward: false },
        "AddForceToAllRigidbodyChildren" => {
            let velocity = data.f32()?;
            Part::LaunchForce { velocity, whole_tree: true, own_forward: data.script_bool()? }
        }
        "MoveObject" => Part::SteadyMove { speed: data.f32()? },
        "Wobble" => {
            let [friction, movement_multiplier, input_velocity, _, _, lerp_back_speed] = data.floats()?;
            Part::Wobble { friction, movement_multiplier, input_velocity, lerp_back_speed }
        }
        "WobbleTrigger" => Part::WobbleTrigger { multiplier: data.f32()? },
        "Translate" => {
            let move_vector = data.floats()?;
            let start_curve = scripts::curve(data)?;
            let [seconds_to_start, seconds_before_starting] = data.floats()?;
            data.script_bool()?;
            Part::Translate { move_vector, start_curve, seconds_to_start, seconds_before_starting }
        }
        "RemoveOffScreen" => Part::RemovedOffScreen,
        "RemoveOnLevelChange" => Part::RemovedOnLevelChange,
        "GhostGun" => {
            data.pointer()?;
            data.pointer()?;
            Part::GhostGun
        }
        "BombSpawn" => Part::BombSpawn,
        "WeaponPickUp" => weapon_pickup(data)?,
        "RemoveAfterSeconds" => Part::RemoveAfter { seconds: data.f32()? },
        "RandomVariation" => {
            let [scale, position, rotation] = data.floats()?;
            Part::RandomVariation { scale, position, rotation }
        }
        "AddForceOverTime" => {
            let direction = scripts::direction(data.i32()?)?;
            Part::SteadyForce { direction, amount: data.f32()? }
        }
        other => return flesh_or_planted_part(data, other),
    }))
}

fn flesh_or_planted_part(data: &mut Reader, script: &str) -> Result<Option<Part>> {
    Ok(Some(match script {
        "DamageEvent" => Part::DamageEvent { damage: data.f32()?, inverse: data.script_bool()? },
        "ForceEvent" => Part::ForceEvent { force: data.f32()?, torso_force: data.f32()? },
        "AddForceToSticky" => Part::AddForceToSticky { force: data.f32()? },
        "StickyObject" => {
            data.pointer()?;
            data.pointer()?;
            let ignore_rotation = data.script_bool()?;
            let [rotation_speed, offset] = data.floats()?;
            data.pointer()?;
            Part::StickyObject { ignore_rotation, rotation_speed, offset }
        }
        "CollisionDamage" => {
            let [damage, push, recoil] = data.floats()?;
            Part::HurtsWhatItTouches { damage, push, recoil }
        }
        "HealthHandler" => {
            let [health, _, since_damage] = data.floats()?;
            let has_weakness = data.script_bool()?;
            data.bytes(data.remaining())?;
            Part::Lives { health, since_damage, has_weakness }
        }
        "BodyPart" => {
            data.pointer()?;
            let softness = data.f32()?;
            data.bytes(data.remaining())?;
            Part::Flesh { softness }
        }
        "Torso" => Part::Torso,
        "Glue" => Part::Glue,
        "AddShake" => Part::ShakesTheCamera(Shake {
            in_the_world: data.floats()?,
            in_itself: data.floats()?,
            toward_the_camera: data.f32()?,
            strength: data.f32()?,
            at_start: data.script_bool()?,
            after_seconds: data.f32()?,
        }),
        "ShrinkOverTime" => Part::Shrinks { seconds: data.f32()? },
        "RandomScale" => Part::RandomSize { between: data.floats()?, curve: scripts::curve(data)? },
        "RayCast" => {
            data.f32()?;
            let mask = data.u32()?;
            data.script_bool()?;
            Part::RayCast { mask }
        }
        "SetScaleByRayCast" => Part::SetScaleByRayCast,
        "PlayRandomClip" => Part::PlayRandomClip { clips: data.list(Reader::pointer)?.len() as i32 },
        "IceDestructionAudio" => Part::IceDestructionAudio { clips: data.list(Reader::pointer)?.len() as i32 },
        "RandomMaterial" => Part::RandomMaterial { possible_materials: data.list(Reader::pointer)?.len() as i32 },
        "TriggerDamageOnce" => {
            let [damage, force, shake] = data.floats()?;
            Part::TriggerDamageOnce { damage, force, shake }
        }
        "TriggerDamage" => Part::BurnsInside { damage_per_second: data.f32()?, push_per_second: data.f32()? },
        "DamagerHolder" => {
            data.pointer()?;
            Part::SparesItsMaker
        }
        _ => return Ok(None),
    }))
}

fn wobble_beside(hierarchy: &Hierarchy, own: &Pointer) -> Option<usize> {
    let parent = hierarchy.nodes[hierarchy.node_of(own)?].parent?;
    hierarchy.active_descendants(parent).into_iter().find(|node| hierarchy.script(*node, "Wobble").is_some())
}

fn skip_flags(data: &mut Reader, count: usize) -> Result<()> {
    for _ in 0..count {
        data.script_bool()?;
    }
    Ok(())
}

fn explosion(data: &mut Reader) -> Result<Explosion> {
    let [radius, force, non_player_force, non_player_velocity_change, damage, screen_shake_force, fall] =
        data.floats()?;
    data.pointer()?;
    Ok(Explosion {
        radius,
        force,
        non_player_force,
        non_player_velocity_change,
        damage,
        screen_shake_force,
        fall,
        auto: data.script_bool()?,
        only_this_layer: data.i32()?,
        spam: data.script_bool()?,
        remove_force: data.script_bool()?,
        stop_after: data.f32()?,
    })
}

fn synced(data: &mut Reader) -> Result<Synced> {
    let stops_when_kinematic = data.script_bool()?;
    data.pointer()?;
    let send_rate = data.f32()?;
    let index = data.script_u16()?;
    let (allow_force_from_client, hard_sync) = (data.script_bool()?, data.script_bool()?);
    skip_flags(data, 1)?;
    let (sync_rotation, only_initial_state) = (data.script_bool()?, data.script_bool()?);
    data.f32()?;
    skip_flags(data, 1)?;
    let (uses_move_along_path, disables_bodies_on_init) = (data.script_bool()?, data.script_bool()?);
    data.floats::<3>()?;
    Ok(Synced {
        index,
        send_rate,
        allow_force_from_client,
        hard_sync,
        sync_rotation,
        only_initial_state,
        uses_move_along_path,
        disables_bodies_on_init,
        stops_when_kinematic,
    })
}

fn state_animation(data: &mut Reader) -> Result<Part> {
    let animates = scripts::animated(data.i32()?, AnimationType::Position, AnimationType::Scale)?;
    let starts_in_first = data.script_bool()?;
    let (rect_scale, scale_with_time_scale) = (data.script_bool()?, data.script_bool()?);
    let _is_animating = data.script_bool()?;
    let axes = scripts::axes(data)?;
    let (first, second) = (scripts::state_curve(data)?, scripts::state_curve(data)?);
    Ok(Part::StateAnimation(StateAnimation {
        animates,
        starts_in_first,
        rect_scale,
        scale_with_time_scale,
        dont_play_for: data.f32()?,
        axes,
        first,
        second,
    }))
}

fn weapon_pickup(data: &mut Reader) -> Result<Part> {
    let id = data.i32()?;
    let [up_force, fly_up_after, _] = data.floats()?;
    data.script_bool()?;
    let [_, cant_be_pickled_up_for] = data.floats()?;
    let send_the_movement_ability = usize::try_from(data.i32()?).ok();
    let unending = data.script_bool()?;
    data.pointer()?;
    data.pointer()?;
    let fly_up_after = fly_up_after.min(f32::MAX);
    Ok(Part::WeaponPickup { id, up_force, fly_up_after, cant_be_pickled_up_for, unending, send_the_movement_ability })
}

fn prune(mut nodes: Vec<Node>) -> (Vec<Node>, Vec<NodeId>) {
    let mut keep: Vec<bool> = nodes.iter().map(|node| !node.parts.is_empty()).collect();
    for part in nodes.iter_mut().flat_map(|node| &mut node.parts) {
        let moved = match part {
            Part::PathMover(mover) => mover.targets.clone(),
            Part::Animator(animator) => animator.nodes_mut().map(|node| *node).collect(),
            _ => {
                let is_for_particles =
                    |call: &&Call| matches!(call.action, CallAction::PlayParticles | CallAction::StopParticles);
                called(part).map_or_else(Vec::new, |calls| {
                    calls.iter().filter(is_for_particles).map(|call| call.node).collect()
                })
            }
        };
        for node in needed_nodes(part).into_iter().map(|node| *node).chain(moved) {
            keep[node as usize] = true;
        }
    }
    for index in (0..nodes.len()).rev() {
        if let (true, Some(parent)) = (keep[index], nodes[index].parent) {
            keep[parent as usize] = true;
        }
    }
    let mut next = 0;
    let new_ids: Vec<Option<NodeId>> = keep
        .iter()
        .map(|kept| {
            kept.then(|| {
                next += 1;
                next - 1
            })
        })
        .collect();
    let new_id = |node: NodeId| new_ids[node as usize];
    let places = (0..).zip(&keep).filter(|(_, kept)| **kept).map(|(place, _)| place).collect();
    let nodes = nodes
        .into_iter()
        .zip(&keep)
        .filter(|(_, kept)| **kept)
        .map(|(mut node, _)| {
            node.parent = node.parent.and_then(new_id);
            node.parts.iter_mut().for_each(|part| renumber(part, &new_id));
            node
        })
        .collect();
    (nodes, places)
}

fn needed_nodes(part: &mut Part) -> Vec<&mut NodeId> {
    match part {
        Part::EnablesAfterFrame { node }
        | Part::HostLever { lever: node, .. }
        | Part::Enables { node, .. }
        | Part::SetPositionByRayCast { target: node }
        | Part::Blinks { node, .. }
        | Part::WobbleRotation { wobble: node, .. }
        | Part::Follows { node, .. } => vec![node],
        Part::Beam { from, to, explosion, .. } => vec![from, to, explosion],
        Part::LavaFlow(LavaFlow { burning, start, end, source, .. }) => vec![burning, start, end, source],
        Part::CountsDown { shows, .. } => shows.iter_mut().collect(),
        _ => vec![],
    }
}

fn called(part: &mut Part) -> Option<&mut Vec<Call>> {
    Some(match part {
        Part::Destructible(piece) => &mut piece.calls,
        Part::CodeAnimation(animation) => &mut animation.on_end,
        Part::Impact(impact) => &mut impact.calls,
        Part::CollisionEvent { calls, .. } | Part::TimeEvent { calls, .. } | Part::OutOfBoundsEvent { calls, .. } => {
            calls
        }
        _ => return None,
    })
}

fn renumber(part: &mut Part, new_id: &impl Fn(NodeId) -> Option<NodeId>) {
    let renumber_nodes = |nodes: &mut Vec<NodeId>| *nodes = nodes.iter().filter_map(|node| new_id(*node)).collect();
    if let Some(calls) = called(part) {
        calls.retain_mut(|call| new_id(call.node).map(|node| call.node = node).is_some());
    }
    match part {
        Part::Joint(joint) => joint.connected = joint.connected.and_then(new_id),
        Part::RandomObjects { nodes } => renumber_nodes(nodes),
        Part::PathMover(mover) => renumber_nodes(&mut mover.targets),
        Part::Animator(animator) => {
            for node in animator.nodes_mut() {
                *node = new_id(*node).unwrap_or_default();
            }
        }
        Part::Snake(snake) => {
            snake.head = snake.head.and_then(new_id);
            renumber_nodes(&mut snake.segments);
        }
        Part::Destructible(piece) => {
            piece.ice_destruction_audio = piece.ice_destruction_audio.and_then(new_id);
        }
        other => {
            for node in needed_nodes(other) {
                *node = new_id(*node).unwrap_or_default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(parent: Option<NodeId>, parts: Vec<Part>) -> Node {
        let (position, rotation, scale) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        Node {
            name: String::new(),
            parent,
            active: true,
            layer: 0,
            position,
            rotation,
            scale,
            parts,
            file_orders: vec![],
        }
    }

    #[test]
    fn pruning_keeps_references_pointing_at_the_same_objects() {
        let call = |node| Call { node, action: CallAction::RockFall };
        let event = Part::TimeEvent {
            seconds: 1.0,
            calls: vec![call(1), call(4), Call { node: 5, action: CallAction::PlayParticles }],
            repeat: false,
            disable_after: 9.0,
            once: false,
            enabled: true,
        };
        let sways =
            |wobble| Part::WobbleRotation { wobble, rotation_amount: 10.0, save_start_value: false, speed: 0.0 };
        let (nodes, places) = prune(vec![
            node(None, vec![event, sways(4)]),
            node(Some(0), vec![]),
            node(Some(0), vec![]),
            node(Some(2), vec![]),
            node(Some(3), vec![Part::FallingRock]),
            node(Some(0), vec![]),
        ]);
        let parents: Vec<_> = nodes.iter().map(|node| node.parent).collect();
        assert_eq!(parents, [None, Some(0), Some(1), Some(2), Some(0)]);
        assert_eq!(places, [0, 2, 3, 4, 5]);
        let Part::TimeEvent { calls, .. } = &nodes[0].parts[0] else { panic!("the event is gone") };
        assert_eq!(calls, &[call(3), Call { node: 4, action: CallAction::PlayParticles }]);
        assert!(matches!(nodes[0].parts[1], Part::WobbleRotation { wobble: 3, .. }));
    }
}
