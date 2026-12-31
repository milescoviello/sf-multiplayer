use sf_physics::Push;
use sf_physics::math::Vec3;
use sf_physics::script::{angle_degrees, cross, direction, length, turn_vector};

use super::{FORWARD, Script};
use crate::moment::Moment;

#[derive(Clone)]
pub struct LookAtVelocity;

pub fn torque_into_the_velocity(forward: Vec3, velocity: Vec3, seconds: f32) -> Vec3 {
    const STRENGTH: f64 = 0.1_f32 as f64;
    let strength = (f64::from(length(velocity)) * f64::from(seconds) * STRENGTH) as f32;
    direction(cross(forward, velocity)) * angle_degrees(forward, velocity) * strength
}

impl Script for LookAtVelocity {
    fn update(&mut self, moment: &mut Moment) {
        let Some(rig) = moment.body() else { return };
        let forward = turn_vector(moment.object().place().rotation, FORWARD);
        let rig = &mut moment.stage.scene.bodies[rig];
        rig.twist(torque_into_the_velocity(forward, rig.velocity, moment.seconds), Push::Acceleration);
    }
}
