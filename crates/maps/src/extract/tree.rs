use std::collections::{BTreeSet, HashMap};

use super::components as unity_part;
use super::hierarchy::{Component, Hierarchy};
use super::scripts::{self, EventCall};
use crate::model::{
    Animated, AreaSpawner, Call, CallAction, CodeAnimation, DelayedSpawn, Destructible, Explosion, Node, NodeId, Part,
    PathMover, Snake, SnakeSpawn, StateAnimation, Synced, Tree,
};
use crate::unity::{FormatError, GameFiles, LocalPointer, Pointer, Reader, Result, fail};

pub struct TreeReader<'a> {
    pub files: &'a GameFiles,
    pub spawnables: &'a HashMap<String, u16>,
    pub ignored: BTreeSet<String>,
}

impl TreeReader<'_> {
    pub fn tree(&mut self, name: &str, hierarchy: &Hierarchy) -> Result<Tree> {
        let mut nodes = Vec::with_capacity(hierarchy.nodes.len());
        for raw in &hierarchy.nodes {
            let mut parts = Vec::new();
            for component in &raw.components {
                let found = self.parts(hierarchy, component).map_err(|error| {
                    let what = component.script.as_deref().unwrap_or("component");
                    FormatError(format!("{name}: {what} (class {}) on {}: {error}", component.class, raw.object.name))
                })?;
                parts.extend(found);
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
            });
        }
        Ok(Tree { name: name.to_owned(), nodes: prune(nodes) })
    }

    fn parts(&mut self, hierarchy: &Hierarchy, component: &Component) -> Result<Vec<Part>> {
        let at = &component.at;
        let joint = |raw: unity_part::RawJoint| -> Result<Part> {
            let connected = hierarchy.owner(self.files, at, raw.connected)?.map(|node| node as NodeId);
            Ok(Part::Joint(crate::model::Joint { connected, ..raw.joint }))
        };
        Ok(vec![match component.class {
            unity_part::BODY => Part::Body(unity_part::body(at.read()?)?),
            unity_part::BOX_COLLIDER
            | unity_part::SPHERE_COLLIDER
            | unity_part::CAPSULE_COLLIDER
            | unity_part::MESH_COLLIDER => Part::Collider(unity_part::collider(self.files, at, component.class)?),
            unity_part::CONFIGURABLE_JOINT => joint(unity_part::configurable_joint(at.read()?)?)?,
            unity_part::CHARACTER_JOINT => joint(unity_part::character_joint(at.read()?)?)?,
            unity_part::CONSTANT_FORCE => match unity_part::constant_force(at.read()?)? {
                (force, relative_force, true) => Part::ConstantForce { force, relative_force },
                _ => return Ok(vec![]),
            },
            unity_part::BEHAVIOUR => {
                let Some(script) = component.script.clone() else { return Ok(vec![]) };
                return self.script_parts(hierarchy, at, &script);
            }
            _ => return Ok(vec![]),
        }])
    }

    fn script_parts(&mut self, hierarchy: &Hierarchy, at: &Pointer, script: &str) -> Result<Vec<Part>> {
        let (enabled, mut data) = scripts::open(at.read()?)?;
        let part = match script {
            "ObjectSpawner" | "SpawnObjectInRandomRange" | "SnakeSpawner" | "SpawnObjectAfterDelay" => {
                self.spawner(at, &mut data, script)?
            }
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

    fn linked_part(
        &mut self,
        hierarchy: &Hierarchy,
        at: &Pointer,
        data: &mut Reader,
        script: &str,
    ) -> Result<Option<Part>> {
        Ok(Some(match script {
            "DestructiblePiece" => {
                let base = synced(data)?;
                let threshold = data.f32()?;
                data.pointer()?;
                let (simple, event) = (data.script_bool()?, data.script_bool()?);
                let calls = scripts::event(data)?;
                data.pointer()?;
                let calls = self.calls(hierarchy, at, calls)?;
                Part::Destructible(Destructible { index: base.index, threshold, simple, event, calls })
            }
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
            "CodeAnimation" => self.code_animation(hierarchy, at, data)?,
            "MoveAlongPathUsingForce" => self.path_mover(hierarchy, at, data)?,
            "SnakeAI" => self.snake(hierarchy, at, data)?,
            "EnableObjectsPerPlayer" => {
                let mut nodes = Vec::new();
                for object in data.list(Reader::pointer)? {
                    nodes.extend(hierarchy.owner(self.files, at, object)?.map(|node| node as NodeId));
                }
                Part::RandomObjects { nodes }
            }
            other => {
                self.ignored.insert(other.to_owned());
                return Ok(None);
            }
        }))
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
                data.script_bool()?;
                let at_node = data.script_bool()?;
                data.script_bool()?;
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
                    always,
                    sync_position,
                })
            }
            "SnakeSpawner" => {
                let raw = data.list(|data| Ok((data.pointer()?, data.floats()?, data.floats()?)))?;
                let mut spawns = Vec::new();
                for (object, rotation, position) in raw {
                    if let Some(spawnable) = self.spawnable(at, object)? {
                        spawns.push(SnakeSpawn { spawnable, rotation, position });
                    }
                }
                Part::SnakeSpawner { spawns }
            }
            "SpawnObjectAfterDelay" => {
                let object = data.pointer()?;
                let seconds = data.f32()?;
                let removes_self = data.script_bool()?;
                data.floats::<3>()?;
                data.script_bool()?;
                data.pointer()?;
                let waits_for_start = data.script_bool()?;
                let explosion = self.explosion_in(at, object)?;
                Part::DelayedSpawn(DelayedSpawn { seconds, removes_self, waits_for_start, explosion })
            }
            other => return fail(format!("{other} spawns nothing")),
        }))
    }

    fn code_animation(&mut self, hierarchy: &Hierarchy, at: &Pointer, data: &mut Reader) -> Result<Part> {
        let animates = scripts::animated(data.i32()?, Animated::Scale, Animated::Position)?;
        let looping = data.script_bool()?;
        let play_on_awake = data.script_bool()?;
        let disables_object = data.script_bool()?;
        data.script_bool()?;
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
        let [speed, gravity, _, _, reach, _, sight] = data.floats()?;
        Ok(Part::Snake(Snake {
            head,
            segments: segments.into_iter().flatten().collect(),
            speed,
            gravity,
            reach,
            sight,
        }))
    }

    fn explosion_in(&self, at: &Pointer, object: LocalPointer) -> Result<Option<Explosion>> {
        let Some(object) = self.files.follow(at, object)? else { return Ok(None) };
        let prefab = Hierarchy::prefab(self.files, &object)?;
        let Ok((_, component)) = prefab.find_script("Explosion") else { return Ok(None) };
        let (_, mut data) = scripts::open(component.at.read()?)?;
        let found = explosion(&mut data)?;
        data.finish()?;
        Ok(Some(found))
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

    fn calls(&mut self, hierarchy: &Hierarchy, at: &Pointer, calls: Vec<EventCall>) -> Result<Vec<Call>> {
        let mut found = Vec::new();
        for call in calls {
            let Some(node) = hierarchy.owner(self.files, at, call.target)? else { continue };
            let target = self.files.follow(at, call.target)?;
            let script = target.as_ref().and_then(|target| self.files.script_name(target));
            let on = call.flag;
            let action = match (script.as_deref(), call.method.as_str()) {
                (None, "SetActive") => CallAction::SetActive { on },
                (None, "set_isKinematic") => CallAction::SetKinematic { on },
                (None, "set_enabled") => CallAction::EnableCollider { on },
                (Some("CodeAnimation"), "Play") => CallAction::PlayAnimation,
                (Some("FallingRock"), "Go") => CallAction::RockGo,
                (Some("FallingRock"), "Fall") => CallAction::RockFall,
                (Some("CodeStateAnimation"), "Switch") => CallAction::SwitchState,
                (Some("SpawnObjectAfterDelay"), "StartCounting") => CallAction::StartCounting,
                (Some("SpawnObjectAfterDelay"), "Spawn") => CallAction::Spawn,
                (Some("PlayMoveAnimations"), "GO") => CallAction::PlayMoves,
                (Some("TimeEvent"), "Go") => CallAction::FireTimeEvent,
                (Some("TimeEvent"), "Stop") => CallAction::StopTimeEvent,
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
        "Prop" => {
            data.pointer()?;
            Part::Prop
        }
        "SetRigidbodySettings" => Part::MaxAngularVelocity { radians_per_second: data.f32()? },
        "IgnorePlayerWhenOffScreen" => Part::HiddenBelowScreen,
        "FallingRock" => Part::FallingRock,
        "KillingFloor" => Part::KillingFloor,
        "TreadMill" => Part::Treadmill,
        "InitWeaponPickUpOnAwake" => Part::RegistersWeaponOnAwake,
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
            data.script_bool()?;
            Part::Pillar { value, value_cap, multiplier: data.f32()?, send_rate }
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
        "RemoveOffScreen" => Part::RemovedOffScreen,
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
        _ => return Ok(None),
    }))
}

fn skip_flags(data: &mut Reader, count: usize) -> Result<()> {
    for _ in 0..count {
        data.script_bool()?;
    }
    Ok(())
}

fn explosion(data: &mut Reader) -> Result<Explosion> {
    let [radius, force, object_force, object_velocity, damage, _, _] = data.floats()?;
    data.pointer()?;
    data.script_bool()?;
    data.i32()?;
    skip_flags(data, 2)?;
    data.f32()?;
    Ok(Explosion { radius, force, object_force, object_velocity, damage })
}

fn synced(data: &mut Reader) -> Result<Synced> {
    let stops_when_kinematic = data.script_bool()?;
    data.pointer()?;
    let send_rate = data.f32()?;
    let index = data.script_u16()?;
    skip_flags(data, 3)?;
    let sync_rotation = data.script_bool()?;
    let only_initial_state = data.script_bool()?;
    data.f32()?;
    skip_flags(data, 2)?;
    data.script_bool()?;
    data.floats::<3>()?;
    Ok(Synced { index, send_rate, sync_rotation, only_initial_state, stops_when_kinematic })
}

fn state_animation(data: &mut Reader) -> Result<Part> {
    let animates = scripts::animated(data.i32()?, Animated::Position, Animated::Scale)?;
    let starts_in_first = data.script_bool()?;
    skip_flags(data, 3)?;
    let axes = scripts::axes(data)?;
    let (first, second) = (scripts::state_curve(data)?, scripts::state_curve(data)?);
    data.f32()?;
    Ok(Part::StateAnimation(StateAnimation { animates, starts_in_first, axes, first, second }))
}

fn weapon_pickup(data: &mut Reader) -> Result<Part> {
    let id = data.i32()?;
    let [up_force, fly_up_after, _] = data.floats()?;
    data.script_bool()?;
    data.floats::<2>()?;
    data.i32()?;
    let unending = data.script_bool()?;
    data.pointer()?;
    data.pointer()?;
    Ok(Part::WeaponPickup { id, up_force, fly_up_after: fly_up_after.min(f32::MAX), unending })
}

fn prune(nodes: Vec<Node>) -> Vec<Node> {
    let mut keep: Vec<bool> = nodes.iter().map(|node| !node.parts.is_empty()).collect();
    for index in (0..nodes.len()).rev() {
        if let (true, Some(parent)) = (keep[index], nodes[index].parent) {
            keep[parent as usize] = true;
        }
    }
    for part in nodes.iter().flat_map(|node| &node.parts) {
        if let Part::PathMover(mover) = part {
            mover.targets.iter().for_each(|target| keep[*target as usize] = true);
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
    nodes
        .into_iter()
        .zip(&keep)
        .filter(|(_, kept)| **kept)
        .map(|(mut node, _)| {
            node.parent = node.parent.and_then(new_id);
            node.parts.iter_mut().for_each(|part| renumber(part, &new_id));
            node
        })
        .collect()
}

fn renumber(part: &mut Part, new_id: &impl Fn(NodeId) -> Option<NodeId>) {
    let renumber_nodes = |nodes: &mut Vec<NodeId>| *nodes = nodes.iter().filter_map(|node| new_id(*node)).collect();
    let calls = match part {
        Part::Joint(joint) => {
            joint.connected = joint.connected.and_then(new_id);
            return;
        }
        Part::RandomObjects { nodes } => return renumber_nodes(nodes),
        Part::PathMover(mover) => return renumber_nodes(&mut mover.targets),
        Part::Snake(snake) => {
            snake.head = snake.head.and_then(new_id);
            return renumber_nodes(&mut snake.segments);
        }
        Part::Destructible(piece) => &mut piece.calls,
        Part::CodeAnimation(animation) => &mut animation.on_end,
        Part::CollisionEvent { calls, .. } | Part::TimeEvent { calls, .. } => calls,
        _ => return,
    };
    calls.retain_mut(|call| new_id(call.node).map(|node| call.node = node).is_some());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(parent: Option<NodeId>, parts: Vec<Part>) -> Node {
        let (position, rotation, scale) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        Node { name: String::new(), parent, active: true, layer: 0, position, rotation, scale, parts }
    }

    #[test]
    fn pruning_keeps_references_pointing_at_the_same_objects() {
        let call = |node| Call { node, action: CallAction::RockFall };
        let event = Part::TimeEvent {
            seconds: 1.0,
            calls: vec![call(1), call(4)],
            repeat: false,
            disable_after: 9.0,
            once: false,
            enabled: true,
        };
        let nodes = prune(vec![
            node(None, vec![event]),
            node(Some(0), vec![]),
            node(Some(0), vec![]),
            node(Some(2), vec![]),
            node(Some(3), vec![Part::FallingRock]),
        ]);
        let parents: Vec<_> = nodes.iter().map(|node| node.parent).collect();
        assert_eq!(parents, [None, Some(0), Some(1), Some(2)]);
        let Part::TimeEvent { calls, .. } = &nodes[0].parts[0] else { panic!("the event is gone") };
        assert_eq!(calls, &[call(3)]);
    }
}
