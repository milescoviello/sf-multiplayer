use std::collections::{BTreeMap, BTreeSet};

use sf_maps::animation::Animator;
use sf_maps::{CallAction, Makes, Part, Shake, Tree, UnityRandom};
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::{Object, stored_rotation};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Frame, Happening, Level, Luck, Side, Stage, count_the_draws_of_a_copy};

use crate::anatomy::Limb;
use crate::attach_object::AttachObject;
use crate::beam::Beam;
use crate::black_hole::BlackHole;
use crate::collision_damage::CollisionDamage;
use crate::explosion::Explosion;
use crate::fighter::{Brawl, Event, Piece, PushKind};
use crate::glue::Glue;
use crate::health_handler::{Damage, HealthHandler};
use crate::kill_all_out_of_range;
use crate::levels::{News, Thing};
use crate::shots::awake;
use crate::snake::Mind;
use crate::sticky_object::StickyObject;
use crate::trigger_damage_once::TriggerDamageOnce;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Shot(usize),
    Effect(usize),
    Spawned(usize),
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
    pub(crate) attach_object: Option<AttachObject>,
    pub(crate) beams: Vec<Beam>,
    explosions: Vec<(ExplosionId, Explosion)>,
    size_at_birth: f32,
    pub(crate) sticky: Option<StickyObject>,
    pub(crate) trigger_damages_once: BTreeMap<usize, TriggerDamageOnce>,
}

#[derive(Default)]
pub(crate) struct Birth {
    pub awakes: Option<UnityRandom>,
    pub sticky: Option<StickyObject>,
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

    pub fn size_the_hole_sucks_with(&self) -> Option<f32> {
        self.black_hole.as_ref()?.sucks_with
    }

    pub fn sight_lengths(&self) -> impl Iterator<Item = f32> {
        let is_sight = |part: &Part| matches!(part, Part::SetScaleByRayCast);
        self.level.tree.nodes.iter().filter(move |node| node.parts.iter().any(is_sight)).map(|node| node.scale[2])
    }

    fn animators(&self) -> impl Iterator<Item = &Animator> {
        parts(&self.level.tree).filter_map(|(_, part)| match part {
            Part::Animator(own) => Some(own),
            _ => None,
        })
    }

    pub fn moved_parts(&self) -> Vec<Object> {
        let translated = parts(&self.level.tree).filter(|(_, part)| matches!(part, Part::Translate { .. }));
        let mut moved: BTreeSet<usize> = translated.map(|(node, _)| node).collect();
        moved.extend(self.animators().flat_map(Animator::moved_nodes).map(|node| node as usize));
        moved.into_iter().map(|node| self.level.object_of(node)).collect()
    }

    pub fn switched_parts(&self) -> Vec<bool> {
        let switched: BTreeSet<_> = self.animators().flat_map(Animator::switched_nodes).collect();
        switched.into_iter().map(|node| self.level.tree.nodes[node as usize].active).collect()
    }
}

/// `Instantiate` rounds the turn it is given to unit length once more, also one that comes from another object.
pub(crate) fn instantiated_at(Transform { position, rotation }: Transform) -> Transform {
    Transform { position, rotation: stored_rotation(rotation) }
}

impl Brawl {
    pub fn make(&mut self, stage: &mut Stage, source: Source, root: Transform, by: Option<usize>) -> Option<u64> {
        self.make_from(stage, source, (root.position, root), by, Birth::default())
    }

    pub(crate) fn make_from(
        &mut self,
        stage: &mut Stage,
        source: Source,
        (born_at, root): (Vec3, Transform),
        by: Option<usize>,
        Birth { awakes, sticky }: Birth,
    ) -> Option<u64> {
        self.throw_out_shells(source);
        if matches!(source, Source::Effect(_)) && self.fire_bullets(stage, source, root, (None, None), awakes.clone()) {
            return None;
        }
        let root = instantiated_at(root);
        let makes = self.anatomy.makes.clone();
        let tree = tree(&makes, source)?;
        self.devices_made += 1;
        let id = self.devices_made;
        let luck = if matches!(source, Source::Spawned(_)) { self.luck() } else { Luck::default() };
        let mut level = Level::build_at(stage, tree, &Transform { position: born_at, ..root }, luck);
        level.write(stage, 0, root);
        if let (Source::Shot(_), Some(by)) = (source, by) {
            level.set_layer_of_the_colliders(stage, self.fighters[by].layer);
        }
        self.tell_who_is_who(&mut level);
        awake(stage, awakes, |stage| level.awake(stage));
        let snake = parts(tree).find_map(|(_, part)| match part {
            Part::Snake(snake) => {
                let mut random = level.snake_draws_from.clone().unwrap_or_else(|| stage.random.clone());
                Some(Mind::new(snake, tree, &level.added.bodies.clone(), (level.luck(), &mut random)))
            }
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
            attach_object: AttachObject::of(&level),
            beams: Beam::all_of(&level),
            explosions: Self::explosions_of(&level, id, (source, by)),
            size_at_birth: tree.nodes.first()?.scale[0],
            sticky,
            trigger_damages_once: BTreeMap::new(),
            level,
        };
        self.devices.insert(id, device);
        self.let_it_begin(stage, Thing::Device(id));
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
        let on_a_map = self.levels.values().find_map(|map| Some(map.object_of(map.node_of(body)?)));
        on_a_map.or_else(|| Some(Object::world().holding_at(&pose, vec3(1.0, 1.0, 1.0))))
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

    pub(crate) fn update_the_device(&mut self, stage: &mut Stage, id: u64) {
        let Some(mut device) = self.devices.remove(&id) else { return };
        self.tell_who_is_who(&mut device.level);
        device.level.before_the_step(stage);
        self.devices.insert(id, device);
        self.push_what_it_sticks_to(stage, id);
        self.at_the_explosions(stage, id, |_| true, Explosion::fixed_update);
        self.update_the_black_hole(stage, id);
    }

    pub(crate) fn let_the_devices_follow(&mut self, stage: &Stage) {
        self.devices.values_mut().for_each(|device| device.level.follow_the_bodies(stage));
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

    pub(crate) fn pass_the_device(&mut self, stage: &mut Stage, frame: Frame, id: u64) {
        self.update_the_sticky_object(stage, id, frame.seconds);
        let Some(mut device) = self.devices.remove(&id) else { return };
        self.tell_who_is_who(&mut device.level);
        device.level.start_the_frame(stage, frame);
        self.devices.insert(id, device);
        self.hear_the_device(stage, id);
        self.charge_the_beams(stage, id, frame.seconds);
        self.guide_the_snake(stage, id, frame.seconds);
    }

    pub(crate) fn go_on_with_the_devices(&mut self, stage: &mut Stage, made_before: u64) {
        for id in self.devices.range(..=made_before).map(|(id, _)| *id).collect::<Vec<_>>() {
            let Some(device) = self.devices.get_mut(&id) else { continue };
            device.level.go_on_after_the_updates(stage);
            self.hear_the_device(stage, id);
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

    pub(crate) fn let_it_begin(&mut self, stage: &mut Stage, made: Thing) {
        if self.is_in_a_step || self.is_updating {
            self.yet_to_begin.push(made);
        } else {
            self.begin(stage, made);
        }
    }

    /// Unity queues the start of what is new with the coroutines, so it comes after the `Update` of everything.
    pub(crate) fn begin_what_was_made(&mut self, stage: &mut Stage) {
        for made in std::mem::take(&mut self.yet_to_begin) {
            self.begin(stage, made);
        }
    }

    fn begin(&mut self, stage: &mut Stage, made: Thing) {
        match made {
            Thing::Device(id) => self.begin_a_device(stage, id),
            Thing::Level(id) => {
                let frame = Frame::of(self.frame_seconds.unwrap_or_default());
                self.levels.get_mut(&id).into_iter().for_each(|level| level.begin(stage, frame));
                self.hear_the_levels(stage);
            }
            Thing::Loose(_) => {}
        }
    }

    fn begin_a_device(&mut self, stage: &mut Stage, id: u64) {
        let frame = Frame::of(self.frame_seconds.unwrap_or(stage.scene.settings.step_seconds));
        let Some(device) = self.devices.get_mut(&id) else { return };
        device.level.start(stage, frame);
        let nodes = device.level.tree.nodes.len();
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

    pub(crate) fn hear_the_devices(&mut self, stage: &mut Stage) {
        for id in self.devices.keys().copied().collect::<Vec<_>>() {
            self.hear_the_device(stage, id);
        }
        self.note_what_the_devices_have();
    }

    pub(crate) fn hear_the_device(&mut self, stage: &mut Stage, id: u64) {
        while let Some(device) = self.devices.get_mut(&id).filter(|device| !device.level.happened.is_empty()) {
            let by = device.by;
            let happened = std::mem::take(&mut device.level.happened);
            let awakes = self.awake_all_at_once(stage, &happened);
            for (what, awakes) in happened.into_iter().zip(awakes) {
                let birth = Birth { awakes, sticky: None };
                match what {
                    Happening::Make { effect, place, hears_who_is_to_blame, .. } => {
                        let by = by.filter(|_| hears_who_is_to_blame);
                        self.make_from(stage, Source::Effect(usize::from(effect)), (place.position, place), by, birth);
                    }
                    Happening::Spawn { spawnable, place, .. } if stage.side.makes_shared_things() => {
                        let source = Source::Spawned(usize::from(spawnable));
                        self.make_from(stage, source, (place.position, place), by, birth);
                    }
                    Happening::Spawn { spawnable, place, degrees, is_shared, .. } if stage.side == Side::Host => {
                        let (spawnable, at) = (usize::from(spawnable), place.position);
                        self.news.push(News::AsksForASpawn { spawnable, at, degrees, is_shared });
                    }
                    Happening::Shake(toward) => self.shakes.push(toward),
                    Happening::Carry { body, by } => self.carry(stage, body, by),
                    Happening::Called { node, action } => self.act_for_a_device(stage, id, node, action),
                    Happening::Gone { node: 0 } => self.unmake(stage, id),
                    Happening::PlayedOneShot { .. }
                    | Happening::PlayedParticles { .. }
                    | Happening::StoppedParticles { .. } => self.news.push(News::OfADevice { device: id, what }),
                    _ => {}
                }
            }
        }
    }

    /// The engine wakes everything that one script makes before it starts the first of it, and both draw luck.
    fn awake_all_at_once(&self, stage: &mut Stage, happened: &[Happening]) -> Vec<Option<UnityRandom>> {
        let mut awakes = Vec::with_capacity(happened.len());
        for what in happened {
            let source = match what {
                Happening::Make { effect, .. } => Some(Source::Effect(usize::from(*effect))),
                Happening::Spawn { spawnable, .. } if stage.side.makes_shared_things() => {
                    Some(Source::Spawned(usize::from(*spawnable)))
                }
                _ => None,
            };
            let tree = source.and_then(|source| self.device_tree(source));
            awakes.push(tree.map(|_| stage.random.clone()));
            stage.random.skip(tree.map_or(0, count_the_draws_of_a_copy));
        }
        awakes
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
                for shake in shakes_called(tree, node, which).copied().collect::<Vec<_>>() {
                    self.shake_by(&shake, &own);
                }
            }
            CallAction::DamageEvent | CallAction::ForceEvent => self.call_the_target(stage, (id, node), action),
            CallAction::PlaySound | CallAction::PlayOneShot { .. } => {
                self.news.push(News::OfADevice { device: id, what: Happening::Called { node, action } });
            }
            _ => {}
        }
    }

    pub(crate) fn bump(&mut self, stage: &mut Stage, Bump { device: id, body, other }: Bump) {
        let struck = other.and_then(|other| self.owners.get(&other).copied());
        let Some(level) = self.devices.get(&id).map(|device| &device.level) else { return };
        let Some(node) = level.node_of(body) else { return };
        let hurts = level.tree.nodes[node].parts.iter().filter_map(|part| match part {
            Part::HurtsWhatItTouches { damage, push, recoil } => {
                Some(CollisionDamage { damage: *damage, force: *push, self_force: *recoil })
            }
            _ => None,
        });
        for (own, (target, _)) in hurts.collect::<Vec<_>>().into_iter().zip(struck) {
            HealthHandler::take_damage(self, stage, target, Damage::by_nobody(own.damage));
            let torso = self.fighters[target].bodies[Limb::Torso as usize];
            let place = stage.scene.place_of_the_object(body).position;
            let ram = own.on_collision_enter(place, stage.scene.bodies[torso].pose().position);
            self.push_away(stage, (target, torso), ram.push);
            stage.scene.bodies[body].shove(ram.recoil, Push::Velocity);
        }
        if let Some(other) = other {
            self.glue_to(stage, id, other);
            self.strike_with(stage, (id, body), (other, struck.map(|(player, _)| player)));
        }
    }

    /// Online the game tells the others of this push and leaves it out where it was dealt.
    fn push_away(&mut self, stage: &mut Stage, (target, torso): (usize, BodyId), force: Vec3) {
        if stage.side.is_online() {
            let (limb, kind) = (Limb::Torso, PushKind::VelocityChange);
            let pushed = Event::Pushed { fighter: target, limb, force, kind, delays_syncing: false };
            self.fighters[target].events.push(pushed);
        } else {
            stage.scene.bodies[torso].shove(force, Push::Velocity);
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
