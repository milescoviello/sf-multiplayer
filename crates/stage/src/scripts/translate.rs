use sf_maps::{CallAction, Curve, evaluate};
use sf_physics::math::Vec3;

use super::Script;
use crate::moment::Moment;
use crate::vector;

#[derive(Clone)]
pub struct Translate {
    move_vector: Vec3,
    start_multiplier: f32,
    start_curve: Curve,
    seconds_to_start: f32,
    seconds_before_starting: f32,
    enabled: bool,
}

impl Translate {
    pub fn start(move_vector: [f32; 3], start_curve: &Curve, [seconds_to_start, before]: [f32; 2]) -> Self {
        Self {
            move_vector: vector(move_vector),
            start_multiplier: if seconds_to_start == 0.0 { 1.0 } else { 0.0 },
            start_curve: start_curve.clone(),
            seconds_to_start,
            seconds_before_starting: before,
            enabled: true,
        }
    }
}

impl Script for Translate {
    fn fixed_update(&mut self, moment: &mut Moment) {
        if !self.enabled {
            return;
        }
        if self.seconds_before_starting > 0.0 {
            self.seconds_before_starting -= moment.seconds;
            return;
        }
        let mut speed = 1.0;
        if self.seconds_to_start != 0.0 {
            if self.start_multiplier < 1.0 {
                let share = f64::from(moment.seconds) / f64::from(self.seconds_to_start);
                self.start_multiplier = (f64::from(self.start_multiplier) + share) as f32;
            } else {
                self.start_multiplier = 1.0;
            }
            speed = evaluate(&self.start_curve, self.start_multiplier);
        }
        let own = moment.object();
        let along = own.turned(self.move_vector * moment.seconds * speed);
        moment.set_position(moment.node, own.place().position + along);
    }

    fn called(&mut self, action: CallAction, _: &mut Moment) {
        if let CallAction::EnableTranslate { on } = action {
            self.enabled = on;
        }
    }
}
