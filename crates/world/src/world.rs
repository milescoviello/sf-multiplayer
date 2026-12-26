use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use glam::{EulerRot, Quat, Vec2, Vec3};
use rapier2d::prelude::*;
use sf_maps::{Accepts, Call, CallAction, MapPack, Part, Tree};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, channel};

use crate::behaviour::{Attached, Behaviour, Outcome, Tick};
use crate::ids::Ids;
use crate::pieces::Piece;
use crate::place::Place;
use crate::players::PlayerBody;
use crate::scene::{HIDDEN_LAYER, NodeId, Scene};
use crate::shots::{Flying, Sticker};
use crate::weapons::{MapWeapon, WeaponCopy};

const SETTLE_SECONDS: f32 = 2.5;
const COUNTDOWN_SECONDS: f32 = 1.0;
const MOST_STEPS_AT_ONCE: u32 = 6;
const HIDDEN_BELOW: f32 = -11.0;
const LOST_BELOW: f32 = -30.0;
const GONE_BELOW: f32 = -60.0;
const NOTICEABLE: f32 = 0.01;
const KEPT_ALIVE: f32 = 3.0;
const NO_INDEX: u16 = u16::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub kind: MsgType,
    pub channel: u8,
    pub body: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectState {
    pub index: u16,
    pub y: f32,
    pub z: f32,
    pub up_y: f32,
    pub up_z: f32,
}

impl ObjectState {
    fn at(index: u16, (place, angle): (Vec2, f32)) -> Self {
        Self { index, y: place.y, z: place.x, up_y: angle.cos(), up_z: -angle.sin() }
    }

    /// The game reads a tilt past a quarter turn as a half turn about every axis.
    pub fn euler_z(&self) -> f32 {
        if self.up_y < 0.0 { 180.0 } else { 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlatformState {
    pub key: [f32; 2],
    pub position: [f32; 3],
    pub state: Vec<u8>,
}

struct SyncedObject {
    index: u16,
    node: NodeId,
    sent: Vec2,
    moved_at: f32,
}

pub(crate) struct Touching {
    pub colliders: [ColliderHandle; 2],
    pub speed: Vec2,
}

#[derive(Default)]
struct Touches(Mutex<Vec<Touching>>);

pub struct World {
    pub(crate) pack: Arc<MapPack>,
    pub(crate) scene: Scene,
    pub(crate) random: fastrand::Rng,
    pub(crate) clock: f32,
    pub(crate) behaviours: Vec<Attached>,
    pub(crate) pieces: HashMap<u16, Piece>,
    pub(crate) players: [Option<PlayerBody>; 4],
    pub(crate) weapon_ids: Ids,
    pub(crate) object_ids: Ids,
    pub(crate) weapons_on_ground: HashSet<u16>,
    pub(crate) map_weapons: Vec<MapWeapon>,
    pub(crate) weapon_copies: HashMap<u16, WeaponCopy>,
    pub(crate) events: Vec<Event>,
    pub(crate) shots: Vec<Flying>,
    pub(crate) stickers: Vec<Sticker>,
    pub(crate) map: Option<usize>,
    owed: f64,
    released: bool,
    fight_at: Option<f32>,
    fighting: bool,
    synced: Vec<SyncedObject>,
    map_infos: Vec<Vec<u8>>,
    pending: Vec<(NodeId, Call)>,
}

impl EventHandler for Touches {
    fn handle_collision_event(
        &self,
        bodies: &RigidBodySet,
        colliders: &ColliderSet,
        event: CollisionEvent,
        _: Option<&ContactPair>,
    ) {
        let CollisionEvent::Started(first, second, _) = event else { return };
        let speed = |collider: ColliderHandle| {
            let body = colliders.get(collider).and_then(|collider| bodies.get(collider.parent()?));
            body.map_or(Vec2::ZERO, RigidBody::linvel)
        };
        let touching = Touching { colliders: [first, second], speed: speed(first) - speed(second) };
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(touching);
    }

    fn handle_contact_force_event(&self, _: f32, _: &RigidBodySet, _: &ColliderSet, _: &ContactPair, _: f32) {}

    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

/// Has to match the client's own rounding bit for bit: it looks platforms up by this key.
fn rounded_key(place: &Place) -> [f32; 2] {
    let quantum = 1.0 / 0.01_f32;
    [place.position.y, place.position.z].map(|value| (value * quantum).round_ties_even() / quantum)
}

impl World {
    pub fn new(pack: Arc<MapPack>, random: fastrand::Rng) -> Self {
        Self {
            scene: Scene::new(&pack.physics),
            pack,
            random,
            clock: 0.0,
            behaviours: vec![],
            pieces: HashMap::new(),
            players: Default::default(),
            weapon_ids: Ids::default(),
            object_ids: Ids::default(),
            weapons_on_ground: HashSet::new(),
            map_weapons: vec![],
            weapon_copies: HashMap::new(),
            events: vec![],
            shots: vec![],
            stickers: vec![],
            map: None,
            owed: 0.0,
            released: false,
            fight_at: None,
            fighting: false,
            synced: vec![],
            map_infos: vec![],
            pending: vec![],
        }
    }

    pub fn unload(&mut self) {
        *self = Self::new(self.pack.clone(), self.random.fork());
    }

    /// The scene file keeps every map 40 units to the side, where the game reads its platforms' keys, and then slides
    /// the map's root to the origin.
    pub fn load(&mut self, scene: u32) {
        self.unload();
        self.map = self.pack.maps.iter().position(|map| map.scene == scene);
        let Some(map) = self.map else { return };
        let pack = self.pack.clone();
        let tree = &pack.maps[map].tree;
        let offset = tree.nodes.first().map_or(Vec3::ZERO, |root| root.position.into());
        self.add_tree(tree, Place { position: -offset, ..Place::ORIGIN }, offset);
        self.register_map_weapons(tree);
        self.choose_random_objects(tree);
    }

    pub(crate) fn add_tree(&mut self, tree: &Tree, root: Place, key_offset: Vec3) -> NodeId {
        let first = self.scene.add(tree, root);
        for (offset, node) in tree.nodes.iter().enumerate() {
            let id = first + offset;
            let place = self.scene.place(id);
            let key = rounded_key(&Place { position: place.position + key_offset, ..place });
            let is_weapon = node.parts.iter().any(|part| matches!(part, Part::WeaponPickup { .. }));
            let luck = node.parts.iter().find_map(|part| match part {
                Part::RandomValue { min, max } => Some(min + self.random.f32() * (max - min)),
                _ => None,
            });
            for part in &node.parts {
                match part {
                    Part::Synced(object) if object.index != NO_INDEX && !is_weapon => {
                        self.object_ids.reserve(object.index);
                        self.follow(object.index, id);
                    }
                    Part::Destructible(piece) if piece.index != NO_INDEX => {
                        self.object_ids.reserve(piece.index);
                        self.follow(piece.index, id);
                        self.pieces.insert(piece.index, Piece::new(id, first, piece.clone()));
                    }
                    _ => {}
                }
                let luck = luck.unwrap_or(1.0);
                let made = Behaviour::new(part, id, first, key, &self.scene, luck, &mut self.random);
                if let Some(kind) = made {
                    self.note_map_info(&kind, node.name.len() as u8);
                    self.behaviours.push(Attached { node: id, kind });
                }
            }
        }
        first
    }

    fn follow(&mut self, index: u16, node: NodeId) {
        let sent = self.scene.pose(node).0;
        self.synced.push(SyncedObject { index, node, sent, moved_at: self.clock });
    }

    fn note_map_info(&mut self, kind: &Behaviour, name_length: u8) {
        if let Behaviour::Animation(animation) = kind
            && animation.motion.synced
            && name_length > 0
        {
            let mut info = Writer::default();
            info.u8(name_length).f32(animation.duration).bytes(&vec![0; name_length as usize - 1]);
            self.map_infos.push(info.finish());
        }
    }

    fn choose_random_objects(&mut self, tree: &Tree) {
        const SHOWN: usize = 3;
        for node in &tree.nodes {
            for part in &node.parts {
                let Part::RandomObjects { nodes } = part else { continue };
                for object in nodes {
                    self.scene.set_active(*object as usize, false);
                }
                let mut info = vec![node.name.len() as u8];
                for _ in 0..SHOWN {
                    let choice = self.random.usize(..nodes.len());
                    self.scene.set_active(nodes[choice] as usize, true);
                    info.push(choice as u8);
                }
                self.map_infos.push(info);
            }
        }
    }

    /// Snakes on a map hatch when it loads in the game; by the start of the fight every client has loaded it as well.
    pub fn start_fight(&mut self) {
        if self.fight_at.is_none() {
            let pack = self.pack.clone();
            if let Some(map) = self.map {
                self.hatch_snakes(&pack.maps[map].tree, 0);
            }
        }
        self.fight_at = Some(self.clock + COUNTDOWN_SECONDS);
    }

    pub fn advance(&mut self, seconds: f64) {
        if self.map.is_none() {
            return;
        }
        let step = self.scene.physics.integration_parameters.dt;
        self.owed = (self.owed + seconds).min(f64::from(step) * f64::from(MOST_STEPS_AT_ONCE));
        while self.owed >= f64::from(step) {
            self.owed -= f64::from(step);
            self.step(step);
        }
    }

    fn step(&mut self, seconds: f32) {
        self.clock += seconds;
        if !self.released && self.clock >= SETTLE_SECONDS {
            self.released = true;
            self.release(0);
        }
        if !self.fighting && self.fight_at.is_some_and(|at| self.clock >= at) {
            self.fighting = true;
            self.start_synced_animations();
        }
        self.drive_players();
        self.tick_behaviours(seconds);
        self.tick_weapon_copies(seconds);
        self.fly_shots(seconds);
        let touches = Touches::default();
        self.scene.physics.step_with_events(&(), &touches);
        self.tidy_bodies();
        if self.released {
            self.touched(&touches.0.into_inner().unwrap_or_else(PoisonError::into_inner));
        }
    }

    pub(crate) fn release(&mut self, first: NodeId) {
        for node in first..self.scene.nodes.len() {
            let own = &self.scene.nodes[node];
            let has_weight = self.scene.body(node).is_some_and(|body| body.user_data != 0);
            if own.own_body && own.loose_when_released && has_weight {
                self.scene.set_loose(node, true);
            }
        }
    }

    fn start_synced_animations(&mut self) {
        for attached in &mut self.behaviours {
            if let Behaviour::Animation(animation) = &mut attached.kind
                && animation.motion.synced
            {
                animation.play();
            }
        }
    }

    fn tick_behaviours(&mut self, seconds: f32) {
        let mut behaviours = std::mem::take(&mut self.behaviours);
        behaviours.retain(|attached| !self.scene.nodes[attached.node].gone);
        for attached in &mut behaviours {
            let node = attached.node;
            if !self.scene.is_active(node) {
                continue;
            }
            match &mut attached.kind {
                Behaviour::Snake(snake) => self.guide_snake(node, snake, seconds),
                Behaviour::BlackHole => self.pull_in(node, seconds),
                kind => {
                    let mut tick = Tick { seconds, fighting: self.fighting, random: &mut self.random };
                    match kind.tick(node, &mut self.scene, &mut tick) {
                        Outcome::Nothing => {}
                        Outcome::Calls(first, calls) => self.later(first, &calls),
                        Outcome::Spawn { spawnable, at, rotation, sync } => self.spawn(spawnable, at, rotation, sync),
                        Outcome::Explode(explosion) => {
                            let (center, _) = self.scene.pose(node);
                            self.explode(center, &explosion, Some(node));
                        }
                        Outcome::Beam { from, to, explosion } => self.fire_beam(node, from, to, &explosion),
                        Outcome::Make { effect, removes } => {
                            let place = self.scene.place(node);
                            let (at, _) = self.scene.pose(node);
                            self.make(effect, at, place.rotation);
                            if removes {
                                self.scene.remove(node);
                            }
                        }
                        Outcome::Remove => self.scene.remove(node),
                    }
                }
            }
        }
        behaviours.append(&mut self.behaviours);
        self.behaviours = behaviours;
        for (first, call) in std::mem::take(&mut self.pending) {
            self.perform(first, &call);
        }
    }

    fn later(&mut self, first: NodeId, calls: &[Call]) {
        self.pending.extend(calls.iter().map(|call| (first, call.clone())));
    }

    pub(crate) fn perform(&mut self, first: NodeId, call: &Call) {
        let node = first + call.node as usize;
        match call.action {
            CallAction::SetActive { on } => self.scene.set_active(node, on),
            CallAction::Destroy => self.scene.remove(node),
            CallAction::SetKinematic { on } => self.scene.set_loose(node, !on),
            CallAction::EnableCollider { on } => self.scene.enable_colliders(node, on),
            CallAction::RockFall => {
                self.scene.enable_colliders(node, false);
                self.scene.set_loose(node, true);
            }
            action => {
                for attached in self.behaviours.iter_mut().filter(|attached| attached.node == node) {
                    attached.kind.call(action);
                }
            }
        }
    }

    fn tidy_bodies(&mut self) {
        for node in 0..self.scene.nodes.len() {
            if !self.scene.nodes[node].own_body || self.scene.nodes[node].gone {
                continue;
            }
            let (top_spin, layer) = (self.scene.nodes[node].top_spin, self.scene.nodes[node].layer);
            let Some(body) = self.scene.body_mut(node).filter(|body| body.is_dynamic()) else { continue };
            let (height, spin) = (body.translation().y, body.angvel());
            if spin.abs() > top_spin {
                body.set_angvel(spin.clamp(-top_spin, top_spin), false);
            }
            if height < GONE_BELOW {
                self.scene.set_loose(node, false);
            }
            let hide = self.scene.nodes[node].hides_below && height < HIDDEN_BELOW;
            if hide != self.scene.nodes[node].hidden {
                self.scene.nodes[node].hidden = hide;
                self.scene.set_layer(node, if hide { HIDDEN_LAYER } else { layer });
            }
        }
    }

    fn touched(&mut self, touches: &[Touching]) {
        let mut calls = Vec::new();
        for touching in touches {
            let [first, second] = touching.colliders;
            for (own, other) in [(first, second), (second, first)] {
                let Some(node) = self.scene.node_of_collider(own) else { continue };
                let Some(body) = self.scene.nodes[node].body.and_then(|body| self.scene.node_of(body)) else {
                    continue;
                };
                let by_player = self.scene.is_player(other);
                self.touch_events(body, by_player, &mut calls);
                if !by_player {
                    self.hit_piece(body, other, touching.speed);
                }
            }
        }
        for (first, call) in calls {
            self.perform(first, &call);
        }
    }

    fn touch_events(&mut self, node: NodeId, by_player: bool, found: &mut Vec<(NodeId, Call)>) {
        for attached in self.behaviours.iter_mut().filter(|attached| attached.node == node) {
            let Behaviour::Touch { calls, ignore, accepts, done, first } = &mut attached.kind else { continue };
            let wanted = match accepts {
                Accepts::Any => true,
                Accepts::Player => by_player,
                Accepts::NonPlayer => !by_player,
            };
            if !*done && *ignore <= 0.0 && wanted {
                *done = true;
                found.extend(calls.iter().map(|call| (*first, call.clone())));
            }
        }
    }

    pub(crate) fn spawn(&mut self, spawnable: u16, at: Vec3, rotation: Quat, sync: bool) {
        const WEAPON: u8 = 1;
        const SYNCED: u8 = 2;
        let pack = self.pack.clone();
        let Some(tree) = pack.spawnables.get(spawnable as usize) else { return };
        let has = |wanted: fn(&Part) -> bool| tree.nodes.iter().flat_map(|node| &node.parts).any(wanted);
        let is_weapon = has(|part| matches!(part, Part::WeaponPickup { .. }));
        // Snakes and barrels need a shared id to chase and blow up for everyone; the game leaves it out on its maps.
        let sync = sync || has(|part| matches!(part, Part::Snake(_) | Part::Destructible(_)));
        let object = sync.then(|| self.object_ids.next());
        let weapon = is_weapon.then(|| self.weapon_ids.next());
        let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
        let mut body = Writer::with_capacity(27);
        body.u16(spawnable).f32(at.y).f32(at.z);
        for angle in [x, y, z] {
            body.f32(angle.to_degrees().rem_euclid(360.0));
        }
        body.u8(if sync { SYNCED } else { 0 } | if is_weapon { WEAPON } else { 0 });
        object.iter().chain(&weapon).for_each(|id| {
            body.u16(*id);
        });
        self.weapons_on_ground.extend(weapon);
        self.events.push(Event { kind: MsgType::OBJECT_SPAWNED, channel: channel::DEFAULT, body: body.finish() });
        self.place_spawned(tree, Vec3::new(0.0, at.y, at.z), rotation, object);
    }

    pub fn spawn_object(&mut self, request: &[u8]) {
        let mut reader = Reader::new(request);
        let Some(spawnable) = reader.u16() else { return };
        let mut numbers = [0.0; 5];
        for number in &mut numbers {
            let Some(value) = reader.f32().filter(|value: &f32| f32::is_finite(*value)) else { return };
            *number = value;
        }
        let [height, across, x, y, z] = numbers;
        let pack = self.pack.clone();
        if let Some(tree) = pack.spawnables.get(spawnable as usize) {
            let rotation = Quat::from_euler(EulerRot::YXZ, y.to_radians(), x.to_radians(), z.to_radians());
            self.place_spawned(tree, Vec3::new(0.0, height, across), rotation, None);
        }
    }

    pub(crate) fn place_spawned(&mut self, tree: &Tree, at: Vec3, rotation: Quat, object: Option<u16>) -> NodeId {
        let original = tree.nodes.first().map_or(Place::ORIGIN, Place::of);
        let turned = rotation * original.rotation.inverse();
        let root = Place { position: at - turned * original.position, rotation: turned, scale: Vec3::ONE };
        let followed = self.synced.len();
        let first = self.add_tree(tree, root, Vec3::ZERO);
        self.synced.truncate(followed);
        self.release(first);
        for attached in self.behaviours.iter_mut().filter(|attached| attached.node >= first) {
            if let Behaviour::Snake(snake) = &mut attached.kind {
                snake.object = object;
            }
        }
        if let Some(object) = object {
            self.rename_piece(first, object);
            self.weapon_copies.insert(object, WeaponCopy::plain(first));
        }
        self.launch(tree, first);
        self.hatch_snakes(tree, first);
        first
    }

    fn launch(&mut self, tree: &Tree, first: NodeId) {
        for (offset, node) in tree.nodes.iter().enumerate() {
            for part in &node.parts {
                let Part::LaunchForce { velocity, whole_tree, own_forward } = part else { continue };
                let forward = |world: &Self, node| crate::outline::flat(world.scene.place(node).rotation * Vec3::Z);
                let thrower = first + offset;
                let toward = forward(self, thrower);
                let pushed = if *whole_tree { self.scene.descendants(thrower) } else { vec![thrower] };
                for node in pushed {
                    if !self.scene.nodes[node].own_body {
                        continue;
                    }
                    let toward = if *own_forward { forward(self, node) } else { toward };
                    crate::behaviour::accelerate(&mut self.scene, node, toward * *velocity);
                }
            }
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn has_no_weapon_drops(&self) -> bool {
        self.map.is_some_and(|map| self.pack.maps[map].no_weapon_drops)
    }

    pub fn extra_weapon_delay(&self) -> f64 {
        self.map.map_or(0.0, |map| f64::from(self.pack.maps[map].extra_weapon_delay))
    }

    pub fn map_infos(&self) -> Vec<Vec<u8>> {
        self.map_infos.clone()
    }

    pub fn object_state(&self, object: u16) -> Option<Vec<u8>> {
        let node = self.synced.iter().find(|synced| synced.index == object)?.node;
        let target = self.behaviours.iter().find_map(|attached| match &attached.kind {
            Behaviour::Path(path) if attached.node == node => Some(path.target as u8),
            _ => None,
        })?;
        Some([&object.to_le_bytes()[..], &[target]].concat())
    }

    pub fn push(&mut self, object: u16, part: u8, impulse: [f32; 2]) {
        let Some(node) = self.synced.iter().find(|synced| synced.index == object).map(|synced| synced.node) else {
            return;
        };
        let bodies = self.scene.descendants(node).into_iter().filter(|node| self.scene.nodes[*node].own_body);
        if let Some(body) = bodies.into_iter().nth(part as usize) {
            crate::behaviour::push(&mut self.scene, body, Vec2::new(impulse[1], impulse[0]));
        }
    }

    pub fn objects(&mut self, full: bool) -> Vec<ObjectState> {
        let mut found = Vec::new();
        for object in &mut self.synced {
            if self.scene.nodes[object.node].gone {
                continue;
            }
            let pose = self.scene.pose(object.node);
            if pose.0.y < LOST_BELOW {
                continue;
            }
            let turning = self.scene.body(object.node).is_some_and(|body| body.is_dynamic() && body.is_moving());
            if turning || pose.0.distance(object.sent) > NOTICEABLE {
                object.moved_at = self.clock;
            }
            if full || self.clock - object.moved_at < KEPT_ALIVE {
                object.sent = pose.0;
                found.push(ObjectState::at(object.index, pose));
            }
        }
        found
    }

    pub fn platforms(&self) -> Vec<PlatformState> {
        let mut found = Vec::new();
        for attached in &self.behaviours {
            let (key, state) = match &attached.kind {
                Behaviour::Ghost(ghost) => (ghost.key, vec![u8::from(ghost.on)]),
                Behaviour::Path(path) => (path.key, vec![path.target as u8]),
                Behaviour::Pillar(pillar) => (pillar.key, pillar.value.to_le_bytes().to_vec()),
                _ => continue,
            };
            let (place, _) = self.scene.pose(attached.node);
            let position = [self.scene.place(attached.node).position.x, place.y, place.x];
            found.push(PlatformState { key, position, state });
        }
        found
    }
}
