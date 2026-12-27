use sf_physics::Scene;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, look_along};

use super::rig::{FORWARD, position};
use super::{Fighter, Input};
use crate::anatomy::{Anatomy, Limb};

const STICK_AIMS: f32 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub forward: Vec3,
    pub from: Vec3,
    pub wanted: Vec3,
    rotation: Quat,
    distance: f32,
}

fn forward_of(q: Quat) -> Vec3 {
    let twice = |a: f32, b: f32| f64::from(a * (b * 2.0));
    vec3(0.0, (twice(q.y, q.z) - twice(q.w, q.x)) as f32, (1.0 - (twice(q.x, q.x) + twice(q.y, q.y))) as f32)
}

impl Aim {
    pub fn new(anatomy: &Anatomy, neck: Vec3) -> Self {
        let (forward, rotation) = (FORWARD, look_along(FORWARD));
        Self { forward, from: neck, wanted: forward, rotation, distance: anatomy.aim_distance }
    }

    pub fn rotation(&self) -> Quat {
        self.rotation
    }

    pub fn at(&self) -> Vec3 {
        self.from + self.forward * self.distance
    }

    pub(super) fn turn_to(&mut self, wanted: Vec3) {
        self.wanted = wanted;
        self.settle(look_along(wanted));
    }

    fn settle(&mut self, rotation: Quat) {
        self.rotation = look_along(forward_of(rotation));
        self.forward = forward_of(self.rotation);
    }

    /// Slow weapons turn by the same step every frame, so their aim trembles around where it should be, and the last
    /// digits decide to which side it goes first.
    fn turn_toward(&mut self, wanted: Vec3, holder: &Object, degrees: f32) {
        let unit = |position: Vec3, rotation: Quat| Local { position, rotation, scale: vec3(1.0, 1.0, 1.0) };
        let from = holder.inverse_point(self.from);
        let aimer = holder.holding(unit(from, self.rotation));
        let helper = holder.holding(unit(from, look_along(wanted)));
        let there = helper.holding(unit(vec3(0.0, 0.0, self.distance), Quat::IDENTITY)).place().position;
        let is_above = aimer.inverse_point(there).y > 0.0;
        let step = from_euler_degrees([if is_above { -degrees } else { degrees }, 0.0, 0.0]);
        self.wanted = wanted;
        self.settle(self.rotation * step);
    }
}

fn is_moved([x, y]: [f32; 2]) -> bool {
    f64::from(x).hypot(f64::from(y)) > f64::from(STICK_AIMS)
}

impl Fighter {
    pub(super) fn take_aim(&mut self, anatomy: &Anatomy, input: &Input, seconds: f32) {
        const AT_ONCE: f32 = 10_000.0;
        let stick = [input.aim, input.movement].into_iter().find(|stick| is_moved(*stick));
        let Some([across, up]) = stick else { return };
        let wanted = vec3(0.0, up, -across);
        match self.armament(anatomy).map(|armament| armament.settings.gradual_rotation_speed) {
            Some(speed) if speed <= AT_ONCE => self.aim.turn_toward(wanted, &self.holder, speed * seconds),
            _ => self.aim.turn_to(wanted),
        }
    }

    pub(super) fn carry_the_aim(&mut self, scene: &Scene) {
        self.aim.from = position(scene, self.body(Limb::Neck)) - self.just_blinked_by;
    }
}
