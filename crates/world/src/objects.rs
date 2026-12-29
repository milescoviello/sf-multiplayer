use sf_characters::MAP;
use sf_physics::Push;
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::script::length;
use sf_physics::{Body, BodyId};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, channel};
use sf_stage::State;

use crate::world::{Event, World};

const HUNDREDTHS: f32 = 100.0;
const LOST_BELOW: f32 = -30.0;
const NOTICEABLE: f32 = 0.01;
const KEPT_ALIVE_SECONDS: f64 = 3.0;
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectState {
    pub index: u16,
    pub y: f32,
    pub z: f32,
    pub up_y: f32,
    pub up_z: f32,
}

impl ObjectState {
    fn at(index: u16, place: &Transform) -> Self {
        let up = place.rotation.rotate(UP);
        Self { index, y: place.position.y, z: place.position.z, up_y: up.y, up_z: up.z }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Thing {
    Node { level: u64, node: usize },
    Device(u64),
    Loose(BodyId),
}

impl Thing {
    pub fn of(made: sf_characters::Thing) -> Self {
        match made {
            sf_characters::Thing::Level(level) => Self::Node { level, node: 0 },
            sf_characters::Thing::Device(device) => Self::Device(device),
            sf_characters::Thing::Loose(body) => Self::Loose(body),
        }
    }
}

pub(crate) struct Followed {
    index: u16,
    thing: Thing,
    sent: Vec3,
    moved_at: f64,
    since_update: f32,
    was_moving: bool,
    chased: Option<u8>,
    told_at: f64,
}

fn is_moving(body: &Body) -> bool {
    !body.is_kinematic && !body.sleep.asleep
}

impl World {
    pub(crate) fn follow(&mut self, index: u16, thing: Thing) {
        self.object_ids.reserve(index);
        self.followed.retain(|own| own.index != index);
        self.followed.push(Followed {
            index,
            thing,
            sent: self.place_of(thing).map_or(Vec3::ZERO, |place| place.position),
            moved_at: self.now,
            since_update: 0.0,
            was_moving: true,
            chased: None,
            told_at: f64::NEG_INFINITY,
        });
    }

    fn body_of(&self, thing: Thing) -> Option<&Body> {
        let body = match thing {
            Thing::Node { level, node } => self.level(level)?.added.bodies[node]?,
            Thing::Device(_) => return None,
            Thing::Loose(body) => self.brawl.loose.contains_key(&body).then_some(body)?,
        };
        Some(&self.stage.scene.bodies[body])
    }

    fn place_of(&self, thing: Thing) -> Option<Transform> {
        match thing {
            Thing::Node { level, node } => Some(self.level(level)?.place_of(node)),
            Thing::Device(device) => Some(self.brawl.devices.get(&device)?.root()),
            Thing::Loose(_) => Some(self.body_of(thing)?.pose()),
        }
    }

    fn node_called(&self, index: u16) -> Option<(u64, usize)> {
        self.followed.iter().find(|own| own.index == index).and_then(|own| match own.thing {
            Thing::Node { level, node } => Some((level, node)),
            _ => None,
        })
    }

    pub(crate) fn forget_what_is_under(&mut self, level: u64, top: usize) {
        let nodes = self.level(level).map_or_else(Vec::new, |level| level.nodes_under(top));
        let is_gone = |thing: Thing| match thing {
            Thing::Node { level: own, node } => own == level && (level != MAP || nodes.contains(&node)),
            _ => false,
        };
        self.followed.retain(|own| !is_gone(own.thing));
        self.platforms.retain(|(node, _)| !is_gone(Thing::Node { level: MAP, node: *node }));
        self.weapons.retain(|_, own| !own.thing.is_some_and(is_gone));
    }

    pub(crate) fn tell_of_a_break(&mut self, level: u64, node: usize, force: Vec3, multiplier: f32) {
        let thing = Thing::Node { level, node };
        let Some(index) = self.followed.iter().find(|own| own.thing == thing).map(|own| own.index) else { return };
        let mut body = Writer::with_capacity(10);
        body.u16(index).i16((force.y * HUNDREDTHS) as i16).i16((force.z * HUNDREDTHS) as i16).f32(multiplier);
        let kind = MsgType::OBJECT_DESTRUCTION_COLLISION;
        self.events.push(Event { kind, channel: channel::OBJECT_EVENT, body: body.finish() });
    }

    pub fn destroy(&mut self, kind: MsgType, body: &[u8]) {
        let mut reader = Reader::new(body);
        let Some((level, node)) = reader.u16().and_then(|index| self.node_called(index)) else { return };
        let Some(level) = self.brawl.levels.get_mut(&level) else { return };
        if matches!(kind, MsgType::OBJECT_SIMPLE_DESTRUCTION | MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT) {
            level.give_way(&mut self.stage, node);
            return;
        }
        let (Some(y), Some(z), Some(multiplier)) = (reader.i16(), reader.i16(), reader.f32()) else { return };
        let force = vec3(0.0, f32::from(y) / HUNDREDTHS, f32::from(z) / HUNDREDTHS);
        if multiplier.is_finite() && length(force) > 0.0 {
            level.break_at(&mut self.stage, node, force, multiplier);
        }
    }

    pub fn push(&mut self, object: u16, part: u8, [y, z]: [f32; 2]) {
        let Some((level, node)) = self.node_called(object) else { return };
        let Some(level) = self.level(level) else { return };
        let mut bodies = level.nodes_under(node).into_iter().filter_map(|node| level.added.bodies[node]);
        if let Some(body) = bodies.nth(usize::from(part)) {
            self.stage.scene.bodies[body].shove(vec3(0.0, y, z), Push::Impulse);
        }
    }

    pub fn object_state(&self, object: u16) -> Option<Vec<u8>> {
        let (level, node) = self.node_called(object)?;
        let target = self.level(level)?.states().find_map(|(own, state)| match state {
            State::Path { target } if own == node => Some(target as u8),
            _ => None,
        })?;
        Some([&object.to_le_bytes()[..], &[target]].concat())
    }

    pub fn objects(&mut self, full: bool) -> Vec<ObjectState> {
        let mut followed = std::mem::take(&mut self.followed);
        let mut found = Vec::new();
        for own in followed.iter_mut().filter(|own| matches!(own.thing, Thing::Node { level: MAP, .. })) {
            let Some(place) = self.place_of(own.thing).filter(|place| place.position.y >= LOST_BELOW) else { continue };
            if self.body_of(own.thing).is_some_and(is_moving) || length(place.position - own.sent) > NOTICEABLE {
                own.moved_at = self.now;
            }
            if full || self.now - own.moved_at < KEPT_ALIVE_SECONDS {
                own.sent = place.position;
                found.push(ObjectState::at(own.index, &place));
            }
        }
        self.followed = followed;
        found
    }

    pub fn platforms(&self) -> Vec<PlatformState> {
        let Some(level) = self.level(MAP) else { return vec![] };
        let states = level.states().filter_map(|(node, state)| {
            let (_, key) = self.platforms.iter().find(|(own, _)| *own == node)?;
            let state = match state {
                State::Ghost { is_on } => vec![u8::from(is_on)],
                State::Path { target } => vec![target as u8],
                State::Pillar { value } => value.to_le_bytes().to_vec(),
                State::Animation { .. } => return None,
            };
            Some(PlatformState { key: *key, position: level.place_of(node).position.to_array(), state })
        });
        states.collect()
    }

    pub(crate) fn tell_where_things_are(&mut self, seconds: f32) {
        const UPDATES_PER_SECOND: f32 = 5.0;
        let mut followed = std::mem::take(&mut self.followed);
        followed.retain(|own| match own.thing {
            Thing::Node { .. } => true,
            Thing::Device(device) => self.brawl.devices.contains_key(&device),
            Thing::Loose(body) => self.brawl.loose.contains_key(&body),
        });
        for own in &mut followed {
            if let Thing::Device(device) = own.thing {
                self.tell_whom_a_snake_chases(device, own);
                continue;
            }
            own.since_update += seconds;
            let is_map = matches!(own.thing, Thing::Node { level: MAP, .. }) && !self.is_a_weapon(own.thing);
            if is_map || own.since_update < 1.0 / UPDATES_PER_SECOND || self.is_in_the_air(own.thing) {
                continue;
            }
            own.since_update = 0.0;
            let moves = self.body_of(own.thing).is_some_and(is_moving);
            if let Some(place) = self.place_of(own.thing).filter(|_| moves || own.was_moving) {
                let state = ObjectState::at(own.index, &place);
                let mut body = Writer::with_capacity(10);
                body.u16(own.index);
                for value in [state.y, state.z, state.up_y, state.up_z] {
                    body.i16((value * HUNDREDTHS) as i16);
                }
                let kind = MsgType::OBJECT_UPDATE;
                self.events.push(Event { kind, channel: channel::OBJECT_UPDATE, body: body.finish() });
            }
            own.was_moving = moves;
        }
        self.followed = followed;
    }

    fn tell_whom_a_snake_chases(&mut self, device: u64, own: &mut Followed) {
        const NOBODY: u8 = u8::MAX;
        const TELLS_EVERY_SECONDS: f64 = 0.5;
        let Some(mind) = self.brawl.devices.get(&device).and_then(|device| device.snake.as_ref()) else { return };
        let chased = mind.ai.target.and_then(|fighter| self.slot_of(fighter));
        if chased == own.chased || self.now - own.told_at < TELLS_EVERY_SECONDS {
            return;
        }
        (own.chased, own.told_at) = (chased, self.now);
        let mut body = Writer::with_capacity(3);
        body.u16(own.index).u8(chased.unwrap_or(NOBODY));
        self.events.push(Event { kind: MsgType::OBJECT_UPDATE, channel: channel::OBJECT_UPDATE, body: body.finish() });
    }
}
