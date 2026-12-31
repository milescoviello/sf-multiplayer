use sf_maps::{Curve, evaluate};
use sf_physics::math::Vec3;
use sf_physics::script::turn_turn;
use sf_physics::unity::{from_euler_degrees, stored_rotation};

use super::{LONGEST_FRAME, Script};
use crate::moment::Moment;
use crate::vector;

#[derive(Clone)]
pub struct Spin {
    vector: Vec3,
    start_multiplier: f32,
    start_curve: Curve,
    seconds_to_start: f32,
    seconds_before_starting: f32,
}

impl Spin {
    pub fn start(spin_vector: [f32; 3], [seconds_to_start, before]: [f32; 2], start_curve: &Curve) -> Self {
        Self {
            vector: vector(spin_vector),
            start_multiplier: if seconds_to_start == 0.0 { 1.0 } else { 0.0 },
            start_curve: start_curve.clone(),
            seconds_to_start,
            seconds_before_starting: before,
        }
    }
}

impl Script for Spin {
    fn update(&mut self, moment: &mut Moment) {
        let seconds = moment.seconds.clamp(0.0, LONGEST_FRAME);
        if self.seconds_before_starting > 0.0 {
            self.seconds_before_starting -= seconds;
            return;
        }
        let mut speed = 1.0;
        if self.seconds_to_start != 0.0 {
            if self.start_multiplier < 1.0 {
                let share = f64::from(seconds) / f64::from(self.seconds_to_start);
                self.start_multiplier = (f64::from(self.start_multiplier) + share) as f32;
            } else {
                self.start_multiplier = 1.0;
            }
            speed = evaluate(&self.start_curve, self.start_multiplier);
        }
        let mut to = moment.local();
        let turn = from_euler_degrees((self.vector * seconds * speed).to_array());
        to.rotation = stored_rotation(turn_turn(to.rotation, turn));
        moment.write(to);
    }
}
