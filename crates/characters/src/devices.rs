use std::sync::Arc;

use sf_maps::{Accepts, Call, CallAction, Direction, Explosion, Makes, Part, Shake, Tree};
use sf_physics::casts::{self, ray};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{length, turn_turn, turn_vector};
use sf_physics::unity::{Local, Object, between, from_euler_degrees, stored_rotation};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::Stage;

use crate::anatomy::Limb;
use crate::black_hole::Hole;
use crate::fighter::{Brawl, Means, Piece};
use crate::glue::Blob;
use crate::shots::MOST_DAMAGE;
use crate::snake::Mind;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const RIGHT: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Shot(usize),
    Effect(usize),
    Spawned(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stuck {
    pub body: Option<BodyId>,
    pub place: Local,
    pub by: Option<usize>,
    pub has_begun_to_push: bool,
}

#[derive(Clone, Copy, Debug)]
struct Fuse {
    node: usize,
    seconds: f32,
    is_burning: bool,
    removes_self: bool,
    rotation: Option<Quat>,
    makes: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
struct Timer {
    node: usize,
    part: usize,
    passed: f32,
    left: f32,
    is_on: bool,
}

#[derive(Clone, Copy, Debug)]
struct ClipShake {
    node: usize,
    at_seconds: f32,
}

#[derive(Clone, Copy, Debug)]
struct Beam {
    seconds: f32,
    node: usize,
    ends: [Vec3; 2],
    explosion: usize,
    damage: f32,
    shake: f32,
    is_spent: bool,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub id: u64,
    pub source: Source,
    pub by: Option<usize>,
    pub root: Transform,
    pub bodies: Vec<Option<BodyId>>,
    pub snake: Option<Mind>,
    pub(crate) age: f32,
    left: f32,
    shrinks_in: Option<f32>,
    stuck: Option<Stuck>,
    fuses: Vec<Fuse>,
    timers: Vec<Timer>,
    clip_shakes: Vec<ClipShake>,
    beams: Vec<Beam>,
    waiting: Vec<(usize, f32)>,
    pub(crate) sights: Vec<(usize, f32)>,
    pub(crate) blob: Option<Blob>,
    pub hole: Option<Hole>,
    has_bumped: bool,
    is_gone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scorch {
    pub device: u64,
    pub beam: usize,
    pub at: Vec3,
    pub toward: Vec3,
}

pub(crate) struct Bump {
    pub device: u64,
    pub body: BodyId,
    pub other: Option<BodyId>,
}

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, y, z)
}

fn quat([x, y, z, w]: [f32; 4]) -> Quat {
    Quat { x, y, z, w }
}

fn parts(tree: &Tree) -> impl Iterator<Item = (usize, usize, &Part)> {
    let nodes = tree.nodes.iter().enumerate();
    nodes.flat_map(|(node, own)| own.parts.iter().enumerate().map(move |(index, part)| (node, index, part)))
}

fn tree(makes: &Makes, source: Source) -> Option<&Tree> {
    match source {
        Source::Shot(weapon) => makes.shots.get(weapon)?.as_ref(),
        Source::Effect(effect) => makes.effects.get(effect),
        Source::Spawned(spawnable) => makes.spawnables.get(spawnable),
    }
}

fn explosions(tree: &Tree, node: usize) -> impl Iterator<Item = &Explosion> {
    tree.nodes[node].parts.iter().filter_map(|part| match part {
        Part::Explosion(explosion) => Some(explosion),
        _ => None,
    })
}

pub(crate) fn shakes(tree: &Tree, node: usize) -> impl Iterator<Item = &Shake> {
    tree.nodes[node].parts.iter().filter_map(|part| match part {
        Part::ShakesTheCamera(shake) => Some(shake),
        _ => None,
    })
}

impl Device {
    fn new(id: u64, source: Source, tree: &Tree, root: Transform, by: Option<usize>) -> Self {
        let mut made = Self {
            id,
            source,
            by,
            root,
            bodies: vec![None; tree.nodes.len()],
            snake: None,
            age: 0.0,
            left: f32::INFINITY,
            shrinks_in: None,
            stuck: None,
            fuses: vec![],
            timers: vec![],
            clip_shakes: vec![],
            beams: vec![],
            waiting: vec![],
            sights: vec![],
            blob: None,
            hole: None,
            has_bumped: false,
            is_gone: false,
        };
        for (node, index, part) in parts(tree) {
            match part {
                Part::RemoveAfter { seconds } if node == 0 => made.left = *seconds,
                Part::DelayedSpawn(spawn) => made.fuses.push(Fuse {
                    node,
                    seconds: spawn.seconds,
                    is_burning: !spawn.waits_for_start,
                    removes_self: spawn.removes_self,
                    rotation: spawn.turned.map(from_euler_degrees).map(stored_rotation),
                    makes: spawn.makes.map(usize::from),
                }),
                Part::Shrinks { seconds } if node == 0 => {
                    (made.left, made.shrinks_in) = (*seconds, Some(*seconds));
                }
                Part::AnimationEvents { events } => {
                    let shakes = events.iter().filter(|event| event.function == "Shake");
                    made.clip_shakes.extend(shakes.map(|event| ClipShake { node, at_seconds: event.time }));
                }
                Part::Enables { node, seconds } => made.waiting.push((*node as usize, *seconds)),
                Part::TimeEvent { disable_after, enabled, .. } => {
                    made.timers.push(Timer { node, part: index, passed: 0.0, left: *disable_after, is_on: *enabled });
                }
                _ => {}
            }
        }
        made
    }

    pub fn size(&self) -> f32 {
        self.shrinks_in.map_or(1.0, |seconds| (1.0 - self.age / seconds).max(0.0))
    }

    pub fn sight_lengths(&self) -> impl Iterator<Item = f32> {
        self.sights.iter().map(|(_, length)| *length)
    }

    pub fn place(&self, tree: &Tree, node: usize, scene: &Scene) -> Transform {
        self.object(tree, node, scene).place()
    }

    pub fn local(&self, tree: &Tree, node: usize, scene: &Scene) -> Local {
        self.object(tree, node, scene).own()
    }

    /// The game's objects follow their bodies only after a step. Until then they stand where a script put them.
    pub(crate) fn object(&self, tree: &Tree, node: usize, scene: &Scene) -> Object {
        let own = &tree.nodes[node];
        let parent = own.parent.map(|parent| self.object(tree, parent as usize, scene));
        let mut scale = vector(own.scale);
        if let Some((_, length)) = self.sights.iter().find(|(sight, _)| *sight == node) {
            scale.z = *length;
        }
        let stored = self.bodies[node].and_then(|body| scene.stored_places.get(&body).copied());
        let followed = match (self.bodies[node], &parent) {
            (Some(body), Some(parent)) => parent.local(&scene.bodies[body].pose(), scale),
            (Some(body), None) => {
                let Transform { position, rotation } = scene.bodies[body].pose();
                Local { position, rotation: stored_rotation(rotation), scale }
            }
            (None, None) => Local { position: self.root.position, rotation: self.root.rotation, scale },
            (None, Some(_)) => Local { position: vector(own.position), rotation: quat(own.rotation), scale },
        };
        let own = Local { scale, ..stored.unwrap_or(followed) };
        parent.map_or_else(|| Object::new(own, []), |parent| parent.holding(own))
    }

    fn follow(&mut self, tree: &Tree, holder: &Object, seconds: f32) {
        let Some(Stuck { place, .. }) = self.stuck else { return };
        let settings = parts(tree).find_map(|(_, _, part)| match part {
            Part::StaysStuck { aside, keeps_rotation, turns_per_second } => {
                Some((*aside, (!keeps_rotation).then_some(*turns_per_second)))
            }
            _ => None,
        });
        let (aside, turns_per_second) = settings.unwrap_or_default();
        let at = holder.holding(place).place();
        self.root.position = at.position + RIGHT * aside;
        if let Some(turns_per_second) = turns_per_second {
            let share = (seconds * turns_per_second).clamp(0.0, 1.0);
            self.root.rotation = stored_rotation(between(self.root.rotation, at.rotation, share));
        }
    }
}

fn launch(stage: &mut Stage, tree: &Tree, device: &Device) {
    for (node, _, part) in parts(tree) {
        let Part::LaunchForce { velocity, whole_tree, own_forward } = part else { continue };
        let forward = turn_vector(device.place(tree, node, &stage.scene).rotation, FORWARD);
        let launched = if *whole_tree { 0..device.bodies.len() } else { node..node + 1 };
        for (node, body) in launched.filter_map(|node| Some((node, device.bodies[node]?))) {
            let toward = if *own_forward {
                turn_vector(device.place(tree, node, &stage.scene).rotation, FORWARD)
            } else {
                forward
            };
            stage.scene.bodies[body].shove(toward * *velocity, Push::Velocity);
        }
    }
}

impl Brawl {
    pub fn make(&mut self, stage: &mut Stage, source: Source, root: Transform, by: Option<usize>) -> Option<u64> {
        self.make_from(stage, source, (root.position, root), by, None)
    }

    pub(crate) fn make_from(
        &mut self,
        stage: &mut Stage,
        source: Source,
        (born_at, root): (Vec3, Transform),
        by: Option<usize>,
        stuck: Option<Stuck>,
    ) -> Option<u64> {
        if matches!(source, Source::Effect(_)) && self.fire_bullets(&stage.scene, source, root, (None, None)) {
            return None;
        }
        let makes = self.anatomy.makes.clone();
        let tree = tree(&makes, source)?;
        self.devices_made += 1;
        let mut device = Device::new(self.devices_made, source, tree, root, by);
        device.stuck = stuck;
        device.hole = Hole::of(tree, self.frame_seconds.unwrap_or(stage.scene.settings.step_seconds));
        device.bodies = stage.add_and_move(tree, Transform { position: born_at, ..root }, root.position);
        if let (Source::Shot(_), Some(by)) = (source, by) {
            for body in device.bodies.iter().copied().flatten() {
                stage.scene.change_layer(body, self.fighters[by].layer);
            }
        }
        launch(stage, tree, &device);
        for (node, _, part) in parts(tree) {
            if let Part::Snake(snake) = part {
                device.snake = Some(Mind::new(snake, tree, &device.bodies, &mut self.luck()));
            }
            if let Part::Beam { seconds, from, to, explosion, damage, shake } = part {
                let end = |node: &u32| device.place(tree, *node as usize, &stage.scene).position;
                let (ends, explosion) = ([end(from), end(to)], *explosion as usize);
                device.beams.push(Beam {
                    seconds: *seconds,
                    node,
                    ends,
                    explosion,
                    damage: *damage,
                    shake: *shake,
                    is_spent: false,
                });
            }
        }
        self.device_bodies.extend(device.bodies.iter().flatten().map(|body| (*body, device.id)));
        let id = device.id;
        self.devices.insert(id, device);
        if self.is_in_a_step {
            self.yet_to_begin.push(id);
        } else {
            self.begin(stage, id);
        }
        Some(id)
    }

    pub(crate) fn object_of(&self, scene: &Scene, body: BodyId) -> Option<Object> {
        let pose = scene.is_here(body).then(|| scene.bodies[body].pose())?;
        match self.owners.get(&body) {
            Some((fighter, Piece::Limb(limb))) => {
                let scale = vector(self.anatomy.tree.nodes[self.anatomy.nodes[*limb as usize]].scale);
                return Some(self.fighters[*fighter].holder.holding_at(&pose, scale));
            }
            Some((fighter, Piece::Weapon)) => return self.fighters[*fighter].weapon_object(&self.anatomy),
            None => {}
        }
        if let Some(device) = self.device_bodies.get(&body).and_then(|device| self.devices.get(device)) {
            let node = device.bodies.iter().position(|own| *own == Some(body))?;
            return Some(device.object(self.device_tree(device.source)?, node, scene));
        }
        Some(Object::world().holding_at(&pose, vector([1.0; 3])))
    }

    pub fn unmake(&mut self, stage: &mut Stage, id: u64) {
        let Some(device) = self.devices.remove(&id) else { return };
        for body in device.bodies.into_iter().flatten() {
            self.device_bodies.remove(&body);
            stage.remove(body);
        }
    }

    pub fn device_tree(&self, source: Source) -> Option<&Tree> {
        tree(&self.anatomy.makes, source)
    }

    pub(crate) fn push_the_devices(&mut self, stage: &mut Stage) {
        let makes = self.anatomy.makes.clone();
        let seconds = stage.scene.settings.step_seconds;
        let mut repeated = Vec::new();
        let is_new = |id: &u64| self.yet_to_begin.contains(id);
        for device in self.devices.values_mut().filter(|device| !is_new(&device.id)) {
            let Some(tree) = tree(&makes, device.source) else { continue };
            for (node, _, part) in parts(tree) {
                match part {
                    Part::SteadyForce { direction, amount } => {
                        let axis = match direction {
                            Direction::Right => RIGHT,
                            Direction::Up => UP,
                            Direction::Forward => FORWARD,
                        };
                        if let Some(body) = device.bodies[node] {
                            let rotation = device.place(tree, node, &stage.scene).rotation;
                            stage.scene.bodies[body].shove(turn_vector(rotation, axis) * *amount, Push::Acceleration);
                        }
                    }
                    Part::PushesWhatItSticksTo { force } => {
                        let turn = device.root.rotation;
                        // The script spends its first step on finding the body it is stuck to.
                        let Some(stuck) = &mut device.stuck else { continue };
                        if let Some(body) = stuck.body
                            && std::mem::replace(&mut stuck.has_begun_to_push, true)
                        {
                            stage.scene.bodies[body].shove(turn_vector(turn, FORWARD) * *force, Push::Force);
                        }
                    }
                    Part::Explosion(explosion) if device.age < explosion.repeats_for - seconds => {
                        repeated.push((device.id, node, *explosion));
                    }
                    _ => {}
                }
            }
        }
        for (id, node, explosion) in repeated {
            self.explode(stage, id, node, &explosion);
        }
    }

    fn explode(&mut self, stage: &mut Stage, id: u64, node: usize, explosion: &Explosion) {
        let makes = self.anatomy.makes.clone();
        let Some(device) = self.devices.get(&id) else { return };
        let Some(tree) = tree(&makes, device.source) else { return };
        let at = device.place(tree, node, &stage.scene).position;
        let spares = tree.nodes[node].parts.iter().any(|part| matches!(part, Part::SparesItsMaker));
        let by = device.by;
        self.blast(stage, at, explosion, by, by.filter(|_| spares));
    }

    /// The engine updates what a script makes from the next frame on.
    pub(crate) fn pass_the_devices(&mut self, stage: &mut Stage, seconds: f32, made_before: u64) {
        const LONGEST: f32 = 0.02;
        let makes = self.anatomy.makes.clone();
        for id in self.devices.keys().copied().filter(|id| *id <= made_before).collect::<Vec<_>>() {
            let stuck_to = self.devices.get(&id).and_then(|device| device.stuck?.body);
            let holder = stuck_to.map_or_else(|| Some(Object::world()), |body| self.object_of(&stage.scene, body));
            let Some(device) = self.devices.get_mut(&id) else { continue };
            let Some(tree) = tree(&makes, device.source) else { continue };
            device.is_gone |= holder.is_none();
            let clip_at = device.age;
            device.age += seconds;
            device.left -= seconds;
            if let Some(hole) = &mut device.hole {
                hole.grow(tree, seconds);
            }
            if let Some(holder) = holder {
                device.follow(tree, &holder, seconds);
            }
            let mut calls = Vec::new();
            for fuse in device.fuses.iter_mut().filter(|fuse| fuse.is_burning) {
                fuse.seconds -= seconds;
                if fuse.seconds < 0.0 {
                    calls.push(Call { node: fuse.node as u32, action: CallAction::Spawn });
                }
            }
            for timer in device.timers.iter_mut().filter(|timer| timer.is_on) {
                let Part::TimeEvent { seconds: due, calls: own, repeat, .. } =
                    &tree.nodes[timer.node].parts[timer.part]
                else {
                    continue;
                };
                timer.passed += seconds.min(LONGEST);
                timer.left -= seconds.min(LONGEST);
                if timer.left >= 0.0 && timer.passed > *due {
                    calls.extend(own.iter().cloned());
                    (timer.passed, timer.is_on) = (0.0, *repeat);
                }
            }
            for ClipShake { node, .. } in device.clip_shakes.extract_if(.., |shake| clip_at >= shake.at_seconds) {
                calls.push(Call { node: node as u32, action: CallAction::Shake });
            }
            let mut awakes = Vec::new();
            device.waiting.retain_mut(|(node, left)| {
                *left -= seconds;
                if *left <= 0.0 {
                    awakes.push(*node);
                }
                *left > 0.0
            });
            for node in awakes {
                self.awaken(stage, id, tree, node);
            }
            self.call(stage, id, &calls);
            self.charge_the_beams(stage, id, seconds);
            self.guide_the_snake(stage, id, seconds);
            if self.devices.get(&id).is_some_and(|device| device.is_gone || device.left < 0.0) {
                self.unmake(stage, id);
            }
        }
    }

    fn awaken(&mut self, stage: &mut Stage, id: u64, tree: &Tree, awake: usize) {
        let Some(device) = self.devices.get_mut(&id) else { return };
        let is_under = |node: usize| {
            std::iter::successors(Some(node), |node| tree.nodes[*node].parent.map(|parent| parent as usize))
                .any(|node| node == awake)
        };
        let mut part = tree.clone();
        for (node, own) in part.nodes.iter_mut().enumerate() {
            if !is_under(node) {
                own.parts.clear();
                continue;
            }
            own.active |= node == awake;
            if own.parts.iter().any(|part| matches!(part, Part::SetScaleByRayCast)) {
                device.sights.push((node, own.scale[2]));
            }
        }
        let made = stage.add(&part, Some(device.root));
        for (node, body) in made.into_iter().enumerate().filter_map(|(node, body)| Some((node, body?))) {
            device.bodies[node] = Some(body);
            self.device_bodies.insert(body, id);
        }
        device.blob = Blob::of(&tree.nodes[awake].parts, device.bodies[awake], &stage.scene).or(device.blob.take());
    }

    pub(crate) fn begin(&mut self, stage: &mut Stage, id: u64) {
        let makes = self.anatomy.makes.clone();
        let Some(tree) = self.devices.get(&id).and_then(|device| tree(&makes, device.source)) else { return };
        for node in 0..tree.nodes.len() {
            for explosion in explosions(tree, node).filter(|explosion| explosion.at_start) {
                self.explode(stage, id, node, explosion);
            }
            for shake in shakes(tree, node).filter(|shake| shake.at_start) {
                let Some(own) = self.devices.get(&id).map(|device| device.object(tree, node, &stage.scene)) else {
                    return;
                };
                self.shake_at_start(&stage.scene, shake, &own);
            }
        }
        let Some((root, by)) = self.devices.get(&id).map(|device| (device.root, device.by)) else { return };
        for (_, _, part) in parts(tree) {
            let Part::SnakeSpawner { spawns } = part else { continue };
            for spawn in spawns {
                let place = Transform {
                    position: root.position + vector(spawn.position),
                    rotation: stored_rotation(turn_turn(root.rotation, from_euler_degrees(spawn.rotation))),
                };
                if self.makes_shared_things {
                    self.make(stage, Source::Spawned(usize::from(spawn.spawnable)), place, by);
                }
            }
            if let Some(device) = self.devices.get_mut(&id) {
                device.is_gone = true;
            }
        }
    }

    pub(crate) fn call(&mut self, stage: &mut Stage, id: u64, calls: &[Call]) {
        let makes = self.anatomy.makes.clone();
        for call in calls {
            let node = call.node as usize;
            let Some(device) = self.devices.get_mut(&id) else { return };
            let Some(tree) = tree(&makes, device.source) else { return };
            match call.action {
                CallAction::Destroy => device.is_gone = true,
                CallAction::StartCounting => {
                    device.fuses.iter_mut().filter(|fuse| fuse.node == node).for_each(|fuse| fuse.is_burning = true);
                }
                CallAction::Explode => {
                    for explosion in explosions(tree, node).filter(|explosion| !explosion.at_start) {
                        self.explode(stage, id, node, explosion);
                    }
                }
                CallAction::Shake => {
                    for shake in shakes(tree, node) {
                        self.shake_from(stage, id, node, shake);
                    }
                }
                CallAction::Wound | CallAction::Shove => {
                    let turn = device.place(tree, node, &stage.scene);
                    if let Some(Stuck { body: Some(body), by: Some(by), .. }) = device.stuck {
                        let is_wound = |part: &&Part| matches!(part, Part::WoundsWhatItSticksTo { .. });
                        let wounds = call.action == CallAction::Wound;
                        for part in tree.nodes[node].parts.iter().filter(|part| is_wound(part) == wounds) {
                            self.work_on_the_target(stage, part, turn, (by, body));
                        }
                    }
                }
                CallAction::Spawn => {
                    let Some(at) = device.fuses.iter().position(|fuse| fuse.node == node) else { continue };
                    let fuse = device.fuses.remove(at);
                    device.is_gone |= fuse.removes_self;
                    let (place, by) = (device.place(tree, node, &stage.scene), device.by);
                    let place = Transform { rotation: fuse.rotation.unwrap_or(place.rotation), ..place };
                    if let Some(effect) = fuse.makes {
                        self.make(stage, Source::Effect(effect), place, by);
                    }
                }
                _ => {}
            }
        }
    }

    fn shake_from(&mut self, stage: &Stage, id: u64, node: usize, shake: &Shake) {
        let Some(device) = self.devices.get(&id).filter(|device| device.age >= shake.after_seconds) else { return };
        let Some(tree) = tree(&self.anatomy.makes, device.source) else { return };
        let own = device.object(tree, node, &stage.scene);
        self.shake_by(shake, &own);
    }

    fn work_on_the_target(&mut self, stage: &mut Stage, part: &Part, own: Transform, (by, body): (usize, BodyId)) {
        let forward = turn_vector(own.rotation, FORWARD);
        let struck = self.owners.get(&body).copied();
        match *part {
            Part::WoundsWhatItSticksTo { damage, from_behind } if !self.fighters[by].is_moved_elsewhere() => {
                let toward = if from_behind { -forward } else { forward };
                match struck {
                    Some((target, Piece::Limb(limb))) => {
                        let damage = damage.min(MOST_DAMAGE) * self.anatomy.softness[limb as usize];
                        self.wound(by, target, damage, Means::Shot, Some((own.position, toward)));
                    }
                    Some((target, Piece::Weapon)) => self.hurt_the_weapon_of(stage, target, damage),
                    None => self.hurt_the_snake(body, |softness| damage.min(MOST_DAMAGE) * softness),
                }
            }
            Part::ShovesWhatItSticksTo { force, torso_force } => {
                let torso = struck.map(|(target, _)| self.fighters[target].bodies[Limb::Torso as usize]);
                for (body, force) in [(Some(body), force), (torso, torso_force)] {
                    if let Some(body) = body.map(|body| &mut stage.scene.bodies[body]) {
                        body.shove(forward * force, Push::Impulse);
                    }
                }
            }
            _ => {}
        }
    }

    pub(crate) fn bump(&mut self, stage: &mut Stage, Bump { device: id, body, other }: Bump) {
        let makes = self.anatomy.makes.clone();
        let struck = other.and_then(|other| self.owners.get(&other).copied());
        let Some(device) = self.devices.get_mut(&id) else { return };
        let Some(tree) = tree(&makes, device.source) else { return };
        let Some(node) = device.bodies.iter().position(|own| *own == Some(body)) else { return };
        let mut called = Vec::new();
        let mut hurts = Vec::new();
        let sticks_to = other.filter(|_| device.blob.is_some());
        for part in &tree.nodes[node].parts {
            match part {
                Part::CollisionEvent { calls, ignore_seconds, accepts } => {
                    let counts = match accepts {
                        Accepts::Any => true,
                        Accepts::Player => struck.is_some(),
                        Accepts::NonPlayer => struck.is_none(),
                    };
                    if counts && device.age >= *ignore_seconds && !device.has_bumped {
                        device.has_bumped = true;
                        called.extend(calls.iter().cloned());
                    }
                }
                Part::HurtsWhatItTouches { damage, push, recoil } => {
                    let Some((target, _)) = struck else { continue };
                    let torso = self.fighters[target].bodies[Limb::Torso as usize];
                    let away = stage.scene.bodies[torso].pose().position - stage.scene.bodies[body].pose().position;
                    let toward = away * (1.0 / away.magnitude().max(f32::MIN_POSITIVE));
                    hurts.push((target, *damage));
                    stage.scene.bodies[torso].shove(toward * *push, Push::Velocity);
                    stage.scene.bodies[body].shove(-toward * *recoil, Push::Velocity);
                }
                _ => {}
            }
        }
        for (target, damage) in hurts {
            self.hurt_by_nobody(target, damage);
        }
        if let Some(other) = sticks_to {
            self.glue_to(stage, id, other);
        }
        self.call(stage, id, &called);
    }

    fn charge_the_beams(&mut self, stage: &mut Stage, id: u64, seconds: f32) {
        let makes: Arc<Makes> = self.anatomy.makes.clone();
        let Some(device) = self.devices.get_mut(&id) else { return };
        let Some(tree) = tree(&makes, device.source) else { return };
        let mut lit = Vec::new();
        for (index, beam) in device.beams.iter_mut().enumerate().filter(|(_, beam)| !beam.is_spent) {
            beam.seconds -= seconds;
            if beam.seconds < 0.0 {
                beam.is_spent = true;
                self.shakes.push(turn_vector(device.root.rotation, FORWARD) * beam.shake);
                let [from, to] = beam.ends;
                lit.extend([(index, *beam), (index, Beam { ends: [to, from], ..*beam })]);
            }
        }
        for (index, beam) in lit {
            self.light_a_beam(stage, id, index, &beam, tree);
        }
    }

    fn light_a_beam(&mut self, stage: &mut Stage, id: u64, index: usize, beam: &Beam, tree: &Tree) {
        const SPARES_THE_MUZZLE: f32 = 0.6;
        let Some(device) = self.devices.get(&id) else { return };
        let (by, muzzle) = (device.by, device.place(tree, beam.node, &stage.scene).position);
        let holder = tree.nodes[beam.explosion].parent;
        let holder = holder.map_or_else(Object::world, |holder| device.object(tree, holder as usize, &stage.scene));
        let [from, to] = beam.ends;
        let (reach, along) = (length(to - from), casts::direction(to - from));
        let shapes = (0..stage.scene.shapes.len()).filter_map(|shape| {
            let own = &stage.scene.shapes[shape];
            let place = own.body.map_or(own.place, |body| stage.scene.bodies[body].pose().child(&own.place));
            Some((own.body, ray(&own.form, &place, from, along, reach)?))
        });
        let facets = self.facets.iter().filter_map(|facet| Some((None, facet.meets(from, along, reach)?)));
        for (body, hit) in shapes.chain(facets).collect::<Vec<_>>() {
            let struck = body.and_then(|body| self.owners.get(&body).copied());
            let is_own = by.is_some() && struck.map(|(target, _)| target) == by;
            if length(hit.point - muzzle) < SPARES_THE_MUZZLE || is_own {
                continue;
            }
            self.scorches.push(Scorch { device: id, beam: index, at: hit.point, toward: hit.normal });
            let there = holder.point(holder.inverse_point(hit.point));
            for explosion in explosions(tree, beam.explosion) {
                self.blast(stage, there, explosion, None, None);
            }
            if by.is_some_and(|by| self.fighters[by].is_moved_elsewhere()) {
                continue;
            }
            match struck.zip(by) {
                Some(((target, Piece::Limb(limb)), by)) => {
                    let damage = beam.damage * self.anatomy.softness[limb as usize];
                    self.wound(by, target, damage, Means::Shot, Some((hit.point, along)));
                }
                Some(((target, Piece::Weapon), _)) => self.hurt_the_weapon_of(stage, target, beam.damage),
                None => body.into_iter().for_each(|body| self.hurt_the_snake(body, |softness| beam.damage * softness)),
            }
        }
    }
}
