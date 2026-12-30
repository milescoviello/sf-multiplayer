use std::collections::BTreeMap;

use sf_maps::{CallAction, Makes, Part, Shake, Tree};
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Local, Object, between, stored_rotation};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Frame, Happening, Level, Stage};

use crate::anatomy::Limb;
use crate::beam::Beam;
use crate::black_hole::BlackHole;
use crate::body_part::{BodyPart, Wound};
use crate::explosion::Explosion;
use crate::fighter::{Brawl, Piece};
use crate::glue::Glue;
use crate::health_handler::{Damage, DamageType, HealthHandler};
use crate::kill_all_out_of_range;
use crate::snake::Mind;
use crate::trigger_damage_once::TriggerDamageOnce;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const RIGHT: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };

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
struct ExplosionId {
    node: usize,
    place: usize,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub id: u64,
    pub source: Source,
    pub by: Option<usize>,
    pub level: Level,
    pub snake: Option<Mind>,
    pub(crate) black_hole: Option<BlackHole>,
    pub(crate) glue: Option<Glue>,
    pub(crate) beams: Vec<Beam>,
    explosions: Vec<(ExplosionId, Explosion)>,
    size_at_birth: f32,
    age: f32,
    stuck: Option<Stuck>,
    pub(crate) trigger_damages_once: BTreeMap<usize, TriggerDamageOnce>,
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

pub(crate) fn parts(tree: &Tree) -> impl Iterator<Item = (usize, &Part)> {
    let nodes = tree.nodes.iter().enumerate();
    nodes.flat_map(|(node, own)| own.parts.iter().map(move |part| (node, part)))
}

pub(crate) fn tree(makes: &Makes, source: Source) -> Option<&Tree> {
    match source {
        Source::Shot(weapon) => makes.shots.get(weapon)?.as_ref(),
        Source::Effect(effect) => makes.effects.get(effect),
        Source::Spawned(spawnable) => makes.spawnables.get(spawnable),
    }
}

pub(crate) fn explosions(tree: &Tree, node: usize) -> impl Iterator<Item = &sf_maps::Explosion> {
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

pub(crate) fn shakes_called(tree: &Tree, node: usize, which: Option<usize>) -> impl Iterator<Item = &Shake> {
    let all = shakes(tree, node).enumerate();
    all.filter(move |(place, _)| which.is_none_or(|which| which == *place)).map(|(_, shake)| shake)
}

impl Device {
    pub fn root(&self) -> Transform {
        self.level.place_of(0)
    }

    pub fn bodies(&self) -> &[Option<BodyId>] {
        &self.level.added.bodies
    }

    pub fn size(&self) -> f32 {
        self.level.tree.nodes[0].scale[0] / self.size_at_birth
    }

    pub fn size_of_the_hole(&self) -> Option<f32> {
        let (hole, _) = parts(&self.level.tree).find(|(_, part)| matches!(part, Part::BlackHole))?;
        Some(self.level.tree.nodes[hole].scale[0])
    }

    pub fn sight_lengths(&self) -> impl Iterator<Item = f32> {
        let is_sight = |part: &Part| matches!(part, Part::SetScaleByRayCast);
        self.level.tree.nodes.iter().filter(move |node| node.parts.iter().any(is_sight)).map(|node| node.scale[2])
    }

    pub fn translated(&self) -> impl Iterator<Item = Object> {
        let moves = |part: &Part| matches!(part, Part::Translate { .. });
        let nodes = self.level.tree.nodes.iter().enumerate();
        nodes.filter(move |(_, node)| node.parts.iter().any(moves)).map(|(node, _)| self.level.object_of(node))
    }

    fn stick_to(&mut self, stage: &mut Stage, holder: &Object, seconds: f32) {
        let Some(Stuck { place, .. }) = self.stuck else { return };
        let settings = parts(&self.level.tree).find_map(|(_, part)| match part {
            Part::StaysStuck { aside, keeps_rotation, turns_per_second } => {
                Some((*aside, (!keeps_rotation).then_some(*turns_per_second)))
            }
            _ => None,
        });
        let (aside, turns_per_second) = settings.unwrap_or_default();
        let at = holder.holding(place).place();
        let mut root = self.root();
        root.position = at.position + RIGHT * aside;
        if let Some(turns_per_second) = turns_per_second {
            let share = (seconds * turns_per_second).clamp(0.0, 1.0);
            root.rotation = stored_rotation(between(root.rotation, at.rotation, share));
        }
        self.level.write(stage, 0, root);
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
        self.throw_out_shells(source);
        if matches!(source, Source::Effect(_)) && self.fire_bullets(stage, source, root, (None, None)) {
            return None;
        }
        let makes = self.anatomy.makes.clone();
        let tree = tree(&makes, source)?;
        self.devices_made += 1;
        let id = self.devices_made;
        let luck = if matches!(source, Source::Spawned(_)) { self.luck() } else { self.luck_of_its_own() };
        let mut level = Level::build_at(stage, tree, &Transform { position: born_at, ..root }, luck);
        level.write(stage, 0, root);
        if let (Source::Shot(_), Some(by)) = (source, by) {
            level.set_layer_of_the_colliders(stage, self.fighters[by].layer);
        }
        self.tell_who_is_who(&mut level);
        level.start(stage, Frame::of(self.frame_seconds.unwrap_or(stage.scene.settings.step_seconds)));
        let snake = parts(tree).find_map(|(_, part)| match part {
            Part::Snake(snake) => Some(Mind::new(snake, tree, &level.added.bodies.clone(), level.luck())),
            _ => None,
        });
        self.device_bodies.extend(level.bodies().map(|body| (body, id)));
        let device = Device {
            id,
            source,
            by,
            snake,
            black_hole: BlackHole::of(&level, by),
            glue: None,
            beams: Beam::all_of(&level),
            explosions: Self::explosions_of(&level, id, (source, by)),
            size_at_birth: tree.nodes.first()?.scale[0],
            age: 0.0,
            stuck,
            trigger_damages_once: BTreeMap::new(),
            level,
        };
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
                let scale = self.anatomy.tree.nodes[self.anatomy.nodes[*limb as usize]].scale;
                return Some(self.fighters[*fighter].holder.holding_at(&pose, Vec3::from_array(scale)));
            }
            Some((fighter, Piece::Weapon)) => return self.fighters[*fighter].weapon_object(&self.anatomy),
            None => {}
        }
        if let Some(device) = self.device_bodies.get(&body).and_then(|device| self.devices.get(device)) {
            return Some(device.level.object_of(device.level.node_of(body)?));
        }
        Some(Object::world().holding_at(&pose, vec3(1.0, 1.0, 1.0)))
    }

    pub fn unmake(&mut self, stage: &mut Stage, id: u64) {
        let Some(device) = self.devices.remove(&id) else { return };
        device.level.leave(stage);
        self.device_bodies.retain(|_, device| *device != id);
    }

    pub fn device_tree(&self, source: Source) -> Option<&Tree> {
        tree(&self.anatomy.makes, source)
    }

    fn note_what_the_devices_have(&mut self) {
        let bodies = |device: &Device| device.level.bodies().map(|body| (body, device.id)).collect::<Vec<_>>();
        self.device_bodies = self.devices.values().flat_map(bodies).collect();
        self.devices.values_mut().for_each(|device| device.glue = device.glue.or_else(|| Glue::of(&device.level)));
    }

    pub(crate) fn push_the_devices(&mut self, stage: &mut Stage) {
        for id in self.devices.keys().copied().filter(|id| !self.yet_to_begin.contains(id)).collect::<Vec<_>>() {
            let Some(mut device) = self.devices.remove(&id) else { continue };
            self.tell_who_is_who(&mut device.level);
            device.level.before_the_step(stage);
            for (_, part) in parts(&device.level.tree) {
                if let Part::PushesWhatItSticksTo { force } = part {
                    let turn = device.level.place_of(0).rotation;
                    // The script spends its first step on finding the body it is stuck to.
                    let Some(stuck) = &mut device.stuck else { continue };
                    if let Some(body) = stuck.body
                        && std::mem::replace(&mut stuck.has_begun_to_push, true)
                    {
                        stage.scene.bodies[body].shove(turn_vector(turn, FORWARD) * *force, Push::Force);
                    }
                }
            }
            self.devices.insert(id, device);
            self.at_the_explosions(stage, id, |_| true, Explosion::fixed_update);
        }
    }

    pub(crate) fn let_the_devices_follow(&mut self, stage: &Stage) {
        self.devices.values_mut().for_each(|device| device.level.follow_the_bodies(stage));
    }

    pub(crate) fn tell_the_devices_what_touched(&mut self, stage: &mut Stage, velocities_before: &[Vec3]) {
        for id in self.devices.keys().copied().collect::<Vec<_>>() {
            if let Some(device) = self.devices.get_mut(&id) {
                device.level.tell_what_touched(stage, velocities_before);
            }
            self.hear_the_device(stage, id);
        }
        self.note_what_the_devices_have();
    }

    /// `SpawnObjectAfterDelay` tells its owner to the first explosion of what it makes. A weapon tells it to none.
    fn explosions_of(level: &Level, id: u64, (source, by): (Source, Option<usize>)) -> Vec<(ExplosionId, Explosion)> {
        let mut damager = by.filter(|_| !matches!(source, Source::Shot(_)));
        let mut found = Vec::new();
        for node in 0..level.tree.nodes.len() {
            let spares = level.tree.nodes[node].parts.iter().any(|part| matches!(part, Part::SparesItsMaker));
            for (place, own) in explosions(&level.tree, node).enumerate() {
                let explosion = Explosion::new(own, damager.take()).of_a_device(id, by.filter(|_| spares));
                found.push((ExplosionId { node, place }, explosion));
            }
        }
        found
    }

    fn at_the_explosions(
        &mut self,
        stage: &mut Stage,
        id: u64,
        is_meant: impl Fn(&ExplosionId) -> bool,
        act: fn(&mut Explosion, &mut Self, &mut Stage, Vec3),
    ) {
        let Some(mut explosions) = self.devices.get_mut(&id).map(|device| std::mem::take(&mut device.explosions))
        else {
            return;
        };
        for (of, own) in explosions.iter_mut().filter(|(of, _)| is_meant(of)) {
            let Some(level) = self.devices.get(&id).map(|device| &device.level) else { return };
            if level.is_active(of.node) {
                let at = level.place_of(of.node).position;
                act(own, self, stage, at);
            }
        }
        if let Some(device) = self.devices.get_mut(&id) {
            device.explosions = explosions;
        }
    }

    /// The engine updates what a script makes from the next frame on.
    pub(crate) fn pass_the_devices(&mut self, stage: &mut Stage, frame: Frame, made_before: u64) {
        for id in self.devices.keys().copied().filter(|id| *id <= made_before).collect::<Vec<_>>() {
            let stuck_to = self.devices.get(&id).and_then(|device| device.stuck?.body);
            let holder = stuck_to.map_or_else(|| Some(Object::world()), |body| self.object_of(&stage.scene, body));
            let Some(mut device) = self.devices.remove(&id) else { continue };
            self.tell_who_is_who(&mut device.level);
            match holder {
                Some(holder) => device.stick_to(stage, &holder, frame.seconds),
                None => device.level.destroy(0),
            }
            device.age += frame.seconds;
            device.level.start_the_frame(stage, frame);
            self.devices.insert(id, device);
            self.hear_the_device(stage, id);
            self.charge_the_beams(stage, id, frame.seconds);
            self.guide_the_snake(stage, id, frame.seconds);
        }
        self.note_what_the_devices_have();
    }

    pub(crate) fn pass_the_late_update_of_new_devices(&mut self, stage: &mut Stage, seconds: f32, made_before: u64) {
        for (_, device) in self.devices.iter_mut().filter(|(id, _)| **id > made_before) {
            device.level.late_update(stage, seconds);
        }
    }

    pub(crate) fn end_the_frame_of_the_devices(&mut self, stage: &mut Stage) {
        for id in self.devices.keys().copied().collect::<Vec<_>>() {
            let Some(device) = self.devices.get_mut(&id) else { continue };
            device.level.end_the_frame(stage);
            self.hear_the_device(stage, id);
            self.send_the_beams_back(stage, id);
        }
        self.note_what_the_devices_have();
    }

    pub(crate) fn begin(&mut self, stage: &mut Stage, id: u64) {
        let Some(nodes) = self.devices.get(&id).map(|device| device.level.tree.nodes.len()) else { return };
        for node in 0..nodes {
            let Some(level) = self.devices.get(&id).map(|device| &device.level) else { return };
            let own = level.object_of(node);
            let shakes: Vec<Shake> = shakes(&level.tree, node).filter(|own| own.at_start).copied().collect();
            self.at_the_explosions(
                stage,
                id,
                |of| of.node == node,
                |own, brawl, stage, at| own.start(brawl, stage, at),
            );
            for shake in &shakes {
                self.shake_at_start(&stage.scene, shake, &own);
            }
        }
        self.hear_the_device(stage, id);
    }

    fn hear_the_device(&mut self, stage: &mut Stage, id: u64) {
        while let Some(device) = self.devices.get_mut(&id).filter(|device| !device.level.happened.is_empty()) {
            let by = device.by;
            for what in std::mem::take(&mut device.level.happened) {
                match what {
                    Happening::Make { effect, place, .. } => {
                        self.make(stage, Source::Effect(usize::from(effect)), place, by);
                    }
                    Happening::Spawn { spawnable, place, .. } if self.makes_shared_things => {
                        self.make(stage, Source::Spawned(usize::from(spawnable)), place, by);
                    }
                    Happening::Shake(toward) => self.shakes.push(toward),
                    Happening::Carry { body, by } => self.carry(stage, body, by),
                    Happening::Called { node, action } => self.act_for_a_device(stage, id, node, action),
                    Happening::Gone { node: 0 } => self.unmake(stage, id),
                    _ => {}
                }
            }
        }
    }

    fn act_for_a_device(&mut self, stage: &mut Stage, id: u64, node: usize, action: CallAction) {
        let Some(device) = self.devices.get(&id) else { return };
        let (own, tree) = (device.level.object_of(node), &device.level.tree);
        match action {
            CallAction::Explode { which } => {
                let is_meant = |of: &ExplosionId| of.node == node && which.is_none_or(|which| which == of.place);
                self.at_the_explosions(stage, id, is_meant, |own, brawl, stage, at| own.explode(brawl, stage, at));
            }
            CallAction::KillAllOutOfRange => kill_all_out_of_range::go(self, stage, own.place().position),
            CallAction::Shake { which } => {
                let is_due = |shake: &&Shake| device.age >= shake.after_seconds;
                for shake in shakes_called(tree, node, which).filter(is_due).copied().collect::<Vec<_>>() {
                    self.shake_by(&shake, &own);
                }
            }
            CallAction::Wound | CallAction::Shove => {
                let Some(Stuck { body: Some(body), by: Some(by), .. }) = device.stuck else { return };
                let is_wound = |part: &&Part| matches!(part, Part::WoundsWhatItSticksTo { .. });
                let wounds = action == CallAction::Wound;
                let called = tree.nodes[node].parts.iter().filter(|part| is_wound(part) == wounds);
                for part in called.cloned().collect::<Vec<_>>() {
                    self.work_on_the_target(stage, &part, own.place(), (by, body));
                }
            }
            _ => {}
        }
    }

    fn work_on_the_target(&mut self, stage: &mut Stage, part: &Part, own: Transform, (by, body): (usize, BodyId)) {
        let forward = turn_vector(own.rotation, FORWARD);
        let struck = self.owners.get(&body).copied();
        match *part {
            Part::WoundsWhatItSticksTo { damage, from_behind } => {
                let toward = if from_behind { -forward } else { forward };
                let wound = Wound { damage, position: own.position, direction: toward, damager: Some(by) };
                BodyPart::take_damage_with_particle(self, stage, body, wound, DamageType::Other);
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
        let struck = other.and_then(|other| self.owners.get(&other).copied());
        let Some(level) = self.devices.get(&id).map(|device| &device.level) else { return };
        let Some(node) = level.node_of(body) else { return };
        let hurts = level.tree.nodes[node].parts.iter().filter_map(|part| match part {
            Part::HurtsWhatItTouches { damage, push, recoil } => Some((*damage, *push, *recoil)),
            _ => None,
        });
        for ((damage, push, recoil), (target, _)) in hurts.collect::<Vec<_>>().into_iter().zip(struck) {
            HealthHandler::take_damage(self, stage, target, Damage::by_nobody(damage));
            let torso = self.fighters[target].bodies[Limb::Torso as usize];
            let away = stage.scene.bodies[torso].pose().position - stage.scene.bodies[body].pose().position;
            let toward = away * (1.0 / away.magnitude().max(f32::MIN_POSITIVE));
            stage.scene.bodies[torso].shove(toward * push, Push::Velocity);
            stage.scene.bodies[body].shove(-toward * recoil, Push::Velocity);
        }
        if let Some(other) = other {
            self.glue_to(stage, id, other);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part, Shake, Tree};

    use super::shakes_called;

    #[test]
    fn a_call_names_one_of_two_shakes_and_an_animation_calls_both() {
        let shake = |strength| {
            Part::ShakesTheCamera(Shake {
                in_the_world: [0.0; 3],
                in_itself: [0.0; 3],
                toward_the_camera: 1.0,
                strength,
                at_start: false,
                after_seconds: 0.0,
            })
        };
        let node = Node {
            name: "Ring".into(),
            parent: None,
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: vec![shake(4.0), Part::Treadmill, shake(2.0)],
            file_orders: vec![],
        };
        let tree = Tree { name: "Ring".into(), nodes: vec![node] };
        let called = |which| shakes_called(&tree, 0, which).map(|shake| shake.strength).collect::<Vec<_>>();
        assert_eq!([called(Some(0)), called(Some(1)), called(None)], [vec![4.0], vec![2.0], vec![4.0, 2.0]]);
    }
}
