use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Object, between, euler_degrees, from_euler_degrees, look_along};

use crate::label::{Font, Label};

pub trait Engine {
    fn random(&mut self) -> &mut UnityRandom;
    fn time(&self) -> f32;
    fn delta_time(&self) -> f32;
    fn fixed_delta_time(&self) -> f32;
    fn default_font(&self) -> Option<Font>;
    fn font(&self, path: &str) -> Option<Font>;
    fn material(&self, path: &str) -> Option<String>;

    fn new_label(&self) -> Label {
        Label::with_the_font(self.default_font())
    }

    fn turned_by_degrees(&self, degrees: Vec3) -> Quat {
        from_euler_degrees(degrees.to_array())
    }

    fn degrees_of(&self, turn: Quat) -> Vec3 {
        euler_degrees(turn)
    }

    fn looking_along(&self, direction: Vec3) -> Quat {
        look_along(direction)
    }

    fn turned(&self, turn: Quat, direction: Vec3) -> Vec3 {
        Object::alone(&Transform { rotation: turn, position: Vec3::ZERO }).turned(direction)
    }

    fn between(&self, from: Quat, to: Quat, share: f32) -> Quat {
        between(from, to, share.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wait {
    Frame,
    EndOfFrame,
    Seconds(f32),
}
