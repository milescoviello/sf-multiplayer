use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::{clamp, turn_turn, turn_vector};

use crate::utility::{inverse_lerp, sign};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GyroAxis {
    X,
    Y,
}

#[derive(Clone, Copy, Debug)]
pub struct UnityGyroAxisSource {
    zero_attitude: Quat,
    pub attitude: Quat,
}

impl Default for UnityGyroAxisSource {
    fn default() -> Self {
        Self::new(Quat::IDENTITY)
    }
}

fn apply_dead_zone(value: f32) -> f32 {
    inverse_lerp(0.05, 1.0, value.abs()) * sign(value)
}

impl UnityGyroAxisSource {
    pub fn new(attitude: Quat) -> Self {
        Self { zero_attitude: attitude, attitude }
    }

    pub fn calibrate(&mut self) {
        self.zero_attitude = self.attitude;
    }

    fn get_attitude(&self) -> Quat {
        let Quat { x, y, z, w } = self.zero_attitude;
        turn_turn(Quat { x: -x, y: -y, z: -z, w }, self.attitude)
    }

    fn get_axis(&self) -> Vec3 {
        const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);
        let vector = turn_vector(self.get_attitude(), FORWARD);
        let part = |value| apply_dead_zone(clamp(value, -1.0, 1.0));
        vec3(part(vector.x), part(vector.y), 0.0)
    }

    pub fn get_value(&self, axis: GyroAxis) -> f32 {
        let at = self.get_axis();
        match axis {
            GyroAxis::X => at.x,
            GyroAxis::Y => at.y,
        }
    }
}
