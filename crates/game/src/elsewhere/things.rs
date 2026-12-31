use std::collections::btree_map::Entry;

use sf_characters::{Device, MAP, PushKind};
use sf_maps::Part;
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::{BodyId, Push};
use sf_stage::{Level, Stage, State, stand_up, turned_toward};

use crate::game::Game;
use crate::multiplayer_manager::Shared;
use crate::network_syncable_object::things::Things;
use crate::network_syncable_object::{self, NetworkSyncableObject};

const UP: Vec3 = vec3(0.0, 1.0, 0.0);

impl Game {
    fn device_of(&self, object: Shared) -> Option<&Device> {
        if let Shared::Device(device) = object { self.brawl.devices.get(&device) } else { None }
    }

    pub(super) fn level_with(&self, object: Shared) -> Option<(&Level, usize)> {
        match object {
            Shared::Part(node) => Some((self.brawl.levels.get(&MAP)?, node)),
            Shared::Level(level, node) => Some((self.brawl.levels.get(&level)?, node)),
            Shared::Device(_) => Some((&self.device_of(object)?.level, 0)),
            Shared::Default | Shared::Destroyed | Shared::Loose(_) => None,
        }
    }

    fn at_the_level<T>(&mut self, object: Shared, act: impl FnOnce(&mut Level, &mut Stage, usize) -> T) -> Option<T> {
        let (level, node) = match object {
            Shared::Part(node) => (self.brawl.levels.get_mut(&MAP)?, node),
            Shared::Level(level, node) => (self.brawl.levels.get_mut(&level)?, node),
            Shared::Device(device) => (&mut self.brawl.devices.get_mut(&device)?.level, 0),
            Shared::Default | Shared::Destroyed | Shared::Loose(_) => return None,
        };
        Some(act(level, &mut self.stage, node))
    }

    fn transform_of(&self, object: Shared) -> Option<Transform> {
        if let Shared::Loose(body) = object {
            return Some(self.stage.scene.place_of_the_object(body));
        }
        self.level_with(object).map(|(level, node)| level.place_of(node))
    }

    fn put(&mut self, object: Shared, place: Transform) {
        if let Shared::Loose(body) = object {
            self.stage.scene.place(body, &place);
        } else {
            self.at_the_level(object, |level, stage, node| level.carry(stage, node, &place));
        }
    }

    fn bodies_of(&self, object: Shared) -> Vec<BodyId> {
        if let Shared::Loose(body) = object {
            return vec![body];
        }
        self.level_with(object).map_or(vec![], |(level, node)| level.bodies_from(node))
    }

    fn component_of(&self, object: Shared) -> Option<NetworkSyncableObject> {
        let of_parts = |parts: &[Part]| parts.iter().find_map(NetworkSyncableObject::of);
        if let Shared::Loose(body) = object {
            return of_parts(&self.brawl.loose.get(&body)?.own().parts);
        }
        self.level_with(object).and_then(|(level, node)| of_parts(&level.tree.nodes[node].parts))
    }

    pub(super) fn meet_a_synced_object(&mut self, object: Shared) {
        if let Some(own) = self.component_of(object) {
            self.syncables.insert(object, own);
            network_syncable_object::awake(self, object);
        }
    }

    pub(super) fn synced_object_with(&self, body: BodyId) -> Option<Shared> {
        if self.brawl.loose.contains_key(&body) {
            return Some(Shared::Loose(body)).filter(|own| self.syncables.contains_key(own));
        }
        if let Some(map) = self.brawl.levels.get(&MAP)
            && let Some(node) = map.node_of(body)
        {
            let nodes = &map.tree.nodes;
            let parent = |node: &usize| nodes[*node].parent.map(|parent| parent as usize);
            let mut above = std::iter::successors(Some(node), parent).map(Shared::Part);
            return above.find(|own| self.syncables.contains_key(own));
        }
        let mut made = self.syncables.keys().filter(|own| matches!(own, Shared::Level(..) | Shared::Device(_)));
        made.find(|own| self.bodies_of(**own).contains(&body)).copied()
    }

    pub(super) fn is_still_there(&self, object: Shared) -> bool {
        match object {
            Shared::Default | Shared::Destroyed => false,
            Shared::Loose(body) => self.brawl.loose.contains_key(&body),
            Shared::Device(_) => self.device_of(object).is_some(),
            Shared::Part(_) | Shared::Level(..) => {
                self.level_with(object).is_some_and(|(level, node)| !level.is_destroyed(node))
            }
        }
    }
}

impl Things for Game {
    fn syncable(&mut self, object: Shared) -> &mut NetworkSyncableObject {
        if let Entry::Vacant(place) = self.syncables.entry(object) {
            place.insert(NetworkSyncableObject::default());
            network_syncable_object::awake(self, object);
        }
        self.syncables.entry(object).or_default()
    }

    fn synced_objects_without_weapons(&self) -> Vec<Shared> {
        let is_a_weapon = |part: &Part| matches!(part, Part::WeaponPickup { .. });
        let is_no_weapon = |own: &Shared| {
            self.level_with(*own).is_some_and(|(level, node)| !level.tree.nodes[node].parts.iter().any(is_a_weapon))
        };
        let made = self.syncables.keys().rev().filter(|own| matches!(own, Shared::Level(..) | Shared::Device(_)));
        let of_the_map = self.brawl.levels.get(&MAP).map_or(vec![], Level::synced_nodes);
        let of_the_map = of_the_map.into_iter().map(Shared::Part).filter(|own| self.syncables.contains_key(own));
        made.copied().chain(of_the_map).filter(is_no_weapon).collect()
    }

    fn is_active_and_enabled(&self, object: Shared) -> bool {
        match object {
            Shared::Loose(body) => self.brawl.loose.contains_key(&body),
            _ => self.level_with(object).is_some_and(|(level, node)| level.is_active(node)),
        }
    }

    fn match_time(&self) -> f32 {
        self.manager.match_time
    }

    fn has_a_snake(&self, object: Shared) -> bool {
        self.device_of(object).is_some_and(|device| device.snake.is_some())
    }

    fn network_force_new_target(&mut self, object: Shared, player: Option<usize>) {
        let Shared::Device(device) = object else { return };
        if let Some(snake) = self.brawl.devices.get_mut(&device).and_then(|device| device.snake.as_mut()) {
            snake.ai.target = player;
        }
    }

    fn current_position_index(&self, object: Shared) -> Option<u8> {
        let (level, node) = self.level_with(object)?;
        level.states().filter(|(own, _)| *own == node).find_map(|(_, state)| match state {
            State::Path { target } => Some(target as u8),
            _ => None,
        })
    }

    fn set_new_position_index(&mut self, object: Shared, index: u8) {
        self.at_the_level(object, |level, stage, node| level.follow_the_host(stage, node, &[index]));
    }

    fn place_and_up_of(&self, object: Shared) -> [Vec3; 2] {
        let place = self.transform_of(object).unwrap_or(Transform::IDENTITY);
        [place.position, turn_vector(place.rotation, UP)]
    }

    /// The engine refuses a place that is not finite and leaves the object where it is.
    fn move_object(&mut self, object: Shared, place: Vec3) {
        let is_finite = place.to_array().iter().all(|part| part.is_finite());
        if let Some(own) = self.transform_of(object).filter(|_| is_finite) {
            self.put(object, Transform { position: place, ..own });
        }
    }

    fn turn_object(&mut self, object: Shared, from: Vec3, toward: Vec3, radians: f32) {
        if let Some(own) = self.transform_of(object).filter(|_| radians.is_finite()) {
            self.put(object, Transform { rotation: stand_up(turned_toward(from, toward, radians)), ..own });
        }
    }

    fn init_rigid_bodies(&mut self, object: Shared) {
        let bodies = self.bodies_of(object);
        for (index, body) in (0_u8..).zip(&bodies) {
            self.rigid_body_indexes.entry(*body).or_insert(index);
        }
        self.all_rigid_bodies.insert(object, bodies);
    }

    fn count_of_bodies(&self, object: Shared) -> usize {
        self.all_rigid_bodies.get(&object).map_or(0, Vec::len)
    }

    fn is_kinematic(&self, object: Shared) -> bool {
        let body = match object {
            Shared::Loose(body) => Some(body),
            _ => self.level_with(object).and_then(|(level, node)| level.added.bodies[node]),
        };
        body.is_some_and(|body| self.stage.scene.bodies[body].is_kinematic)
    }

    fn set_body_kinematic(&mut self, object: Shared, body: usize, is_kinematic: bool) {
        let Some(own) = self.all_rigid_bodies.get(&object).and_then(|all| all.get(body)).copied() else { return };
        self.at_the_level(object, |level, stage, _| level.hold_a_body(stage, own, is_kinematic));
    }

    fn add_force_to_body(&mut self, object: Shared, body: usize, force: Vec3, mode: PushKind) {
        let Some(own) = self.all_rigid_bodies.get(&object).and_then(|all| all.get(body)).copied() else { return };
        let push = match mode {
            PushKind::Force => Push::Force,
            PushKind::Impulse => Push::Impulse,
            PushKind::VelocityChange => Push::Velocity,
            PushKind::Acceleration => Push::Acceleration,
        };
        if self.stage.scene.is_here(own) {
            self.stage.scene.bodies[own].shove(force, push);
        }
    }

    fn network_force_destruction(&mut self, object: Shared, force: Vec3, multiplier: f32) {
        self.at_the_level(object, |level, stage, node| level.break_at(stage, node, force, multiplier));
    }
}
