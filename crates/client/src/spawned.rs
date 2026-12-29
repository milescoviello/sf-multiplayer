use std::collections::HashMap;

use glam::Vec2;
use sf_characters::Source;
use sf_maps::Part;
use sf_physics::math::{Quat, Transform, vec3};
use sf_physics::unity::from_euler_degrees;

use crate::arena::Arena;
use crate::net::{MovedObject, SpawnedObject};

#[derive(Clone, Copy, Debug)]
struct Course {
    toward: Vec2,
    speed: f32,
    up: Vec2,
    turn_per_second: f32,
}

#[derive(Debug, Default)]
pub struct Numbered {
    devices: HashMap<u16, u64>,
    courses: HashMap<u64, Course>,
    heard_at: HashMap<u64, f64>,
}

impl Numbered {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn note(&mut self, object: u16, device: u64) {
        self.devices.insert(object, device);
    }

    fn knows(&self, device: u64) -> bool {
        self.devices.values().any(|known| *known == device)
    }
}

impl Arena {
    pub fn weapon_in(&self, spawnable: u16) -> Option<u8> {
        let tree = self.game.brawl.device_tree(Source::Spawned(usize::from(spawnable)))?;
        let id = tree.nodes.first()?.parts.iter().find_map(|part| match part {
            Part::WeaponPickup { id, .. } => Some(*id),
            _ => None,
        });
        u8::try_from(id?).ok()
    }

    pub fn spawn(&mut self, spawned: &SpawnedObject) {
        let place = Transform {
            position: vec3(0.0, spawned.at.x, spawned.at.y),
            rotation: from_euler_degrees(spawned.degrees),
        };
        let source = Source::Spawned(usize::from(spawned.spawnable));
        let made = self.game.brawl.make(&mut self.game.stage, source, place, None);
        if let Some((object, device)) = spawned.object.zip(made) {
            self.numbered.note(object, device);
            self.numbers_taken = self.numbers_taken.max(object);
        }
    }

    pub fn number_a_new_snake(&mut self, slot: u8) -> Option<u16> {
        let by = Some(self.fighter_of(slot)?);
        let mut snakes = self.game.brawl.devices.values().filter(|device| device.snake.is_some() && device.by == by);
        let device = snakes.find(|device| !self.numbered.knows(device.id))?.id;
        self.numbers_taken += 1;
        self.numbered.note(self.numbers_taken, device);
        Some(self.numbers_taken)
    }

    pub fn let_the_snake_chase(&mut self, object: u16, slot: Option<u8>) {
        let target = slot.and_then(|slot| self.fighter_of(slot));
        let device = self.numbered.devices.get(&object).and_then(|device| self.game.brawl.devices.get_mut(device));
        if let Some(snake) = device.and_then(|device| device.snake.as_mut()) {
            snake.ai.target = target;
        }
    }

    pub fn steer(&mut self, update: &MovedObject) -> bool {
        let Some(device) = self.numbered.devices.get(&update.index).copied() else { return false };
        let Some(made) = self.game.brawl.devices.get(&device) else { return false };
        let Some(body) = made.bodies().first().copied().flatten() else { return false };
        let since =
            self.game.clock.time - self.numbered.heard_at.insert(device, self.game.clock.time).unwrap_or_default();
        let pose = self.game.stage.scene.bodies[body].pose();
        let away = Vec2::from(update.position) - Vec2::new(pose.position.y, pose.position.z);
        let (own, wanted) = (up_of(pose.rotation), Vec2::from(update.up));
        let per_second = 1.0 / (since as f32).max(f32::EPSILON);
        let course = Course {
            toward: away.normalize_or_zero(),
            speed: away.length() * per_second,
            up: wanted,
            turn_per_second: own.angle_to(wanted).abs().to_degrees() * per_second,
        };
        self.numbered.courses.insert(device, course);
        true
    }

    /// The game takes a hundredth of a degree for a radian here, so things turn a little over half as far.
    pub(crate) fn follow_the_courses(&mut self, seconds: f32) {
        const TURN_SHARE: f32 = 0.01;
        self.numbered.courses.retain(|device, _| self.game.brawl.devices.contains_key(device));
        for (device, course) in &self.numbered.courses {
            let Some(body) =
                self.game.brawl.devices.get(device).and_then(|made| made.bodies().first().copied().flatten())
            else {
                continue;
            };
            let pose = self.game.stage.scene.bodies[body].pose();
            let step = course.toward * course.speed * seconds;
            let left = up_of(pose.rotation).angle_to(course.up);
            let turn = left.clamp(-1.0, 1.0).signum() * left.abs().min(course.turn_per_second * TURN_SHARE * seconds);
            let turned = Quat { x: (turn / 2.0).sin(), w: (turn / 2.0).cos(), ..Quat::IDENTITY } * pose.rotation;
            let position = pose.position + vec3(0.0, step.x, step.y);
            self.game.stage.scene.place(body, &Transform { position, rotation: turned });
        }
    }
}

fn up_of(rotation: Quat) -> Vec2 {
    let up = rotation.rotate(vec3(0.0, 1.0, 0.0));
    Vec2::new(up.y, up.z)
}
