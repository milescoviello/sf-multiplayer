use sf_maps::{Curve, evaluate};
use sf_physics::math::Vec3;
use sf_physics::script::turn_turn;
use sf_physics::unity::{from_euler_degrees, stored_rotation};

use super::{LONGEST_FRAME, Script};
use crate::level::Moment;
use crate::vector;

#[derive(Clone)]
pub struct Spin {
    degrees_per_second: Vec3,
    delay: f32,
    start_seconds: f32,
    started: f32,
    curve: Curve,
}

impl Spin {
    pub fn new(degrees_per_second: [f32; 3], start_seconds: f32, delay: f32, curve: &Curve) -> Self {
        let started = if start_seconds == 0.0 { 1.0 } else { 0.0 };
        Self { degrees_per_second: vector(degrees_per_second), delay, start_seconds, started, curve: curve.clone() }
    }
}

impl Script for Spin {
    fn update(&mut self, moment: &mut Moment) {
        let seconds = moment.seconds.clamp(0.0, LONGEST_FRAME);
        if self.delay > 0.0 {
            self.delay -= seconds;
            return;
        }
        let mut speed = 1.0;
        if self.start_seconds != 0.0 {
            let share = f64::from(seconds) / f64::from(self.start_seconds);
            self.started = if self.started < 1.0 { (f64::from(self.started) + share) as f32 } else { 1.0 };
            speed = evaluate(&self.curve, self.started);
        }
        let mut to = moment.local();
        let turn = from_euler_degrees((self.degrees_per_second * seconds * speed).to_array());
        to.rotation = stored_rotation(turn_turn(to.rotation, turn));
        moment.write(to);
    }
}
