use sf_physics::Scene;
use sf_physics::math::{Vec3, vec3};

use super::rig::{direction, position};
use super::{Fighter, Input};
use crate::anatomy::{Anatomy, Limb};

const STICK_AIMS: f32 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub forward: Vec3,
    pub at: Vec3,
}

impl Aim {
    pub fn new(anatomy: &Anatomy, neck: Vec3) -> Self {
        let forward = vec3(0.0, 0.0, 1.0);
        Self { forward, at: neck + forward * anatomy.aim_distance }
    }
}

fn is_moved([x, y]: [f32; 2]) -> bool {
    f64::from(x).hypot(f64::from(y)) > f64::from(STICK_AIMS)
}

impl Fighter {
    pub(super) fn take_aim(&mut self, input: &Input) {
        let stick = [input.aim, input.movement].into_iter().find(|stick| is_moved(*stick));
        if let Some([across, up]) = stick {
            self.aim.forward = direction(vec3(0.0, up, -across));
        }
    }

    pub(super) fn carry_the_aim(&mut self, anatomy: &Anatomy, scene: &Scene) {
        self.aim.at = position(scene, self.body(Limb::Neck)) + self.aim.forward * anatomy.aim_distance;
    }
}
