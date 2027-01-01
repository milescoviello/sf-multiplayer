use sf_maps::{Curve, evaluate};
use sf_physics::math::{Quat, Vec3};
use sf_physics::script::{lerp, turn_turn};
use sf_physics::unity::{Local, from_euler_degrees, stored_rotation};

use super::{LONGEST_FRAME, Script};
use crate::moment::Moment;
use crate::vector;

#[derive(Clone, Debug)]
pub struct Spin {
    vector: Vec3,
    start_multiplier: f32,
    start_curve: Curve,
    seconds_to_start: f32,
    seconds_before_starting: f32,
    when_shoot: bool,
    multiplier: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub since_attack: f32,
    pub weapon_is_active: bool,
}

impl Spin {
    pub fn start(spin_vector: [f32; 3], [seconds_to_start, before]: [f32; 2], start_curve: &Curve) -> Self {
        Self {
            vector: vector(spin_vector),
            start_multiplier: if seconds_to_start == 0.0 { 1.0 } else { 0.0 },
            start_curve: start_curve.clone(),
            seconds_to_start,
            seconds_before_starting: before,
            when_shoot: false,
            multiplier: 1.0,
        }
    }

    pub fn of_a_weapon(spin_vector: [f32; 3], when_shoot: bool) -> Self {
        Self { when_shoot, ..Self::start(spin_vector, [0.0; 2], &Curve::default()) }
    }

    pub fn turn(&mut self, own: Quat, delta_time: f32, hand: Option<Hand>) -> Quat {
        let seconds = delta_time.clamp(0.0, LONGEST_FRAME);
        if self.seconds_before_starting > 0.0 {
            self.seconds_before_starting -= seconds;
            return own;
        }
        if let Some(hand) = hand {
            self.multiplier = if self.when_shoot { self.toward_the_shot(hand, seconds) } else { 0.0 };
        }
        let degrees = self.vector * seconds * self.start_speed(seconds) * self.multiplier;
        stored_rotation(turn_turn(own, from_euler_degrees(degrees.to_array())))
    }

    fn toward_the_shot(&self, hand: Hand, seconds: f32) -> f32 {
        const JUST_SHOT: f32 = 0.2;
        const CHANGES_PER_SECOND: f32 = 5.0;
        let is_shooting = hand.since_attack < JUST_SHOT || hand.weapon_is_active;
        lerp(self.multiplier, if is_shooting { 1.0 } else { 0.0 }, seconds * CHANGES_PER_SECOND)
    }

    fn start_speed(&mut self, seconds: f32) -> f32 {
        if self.seconds_to_start == 0.0 {
            return 1.0;
        }
        if self.start_multiplier < 1.0 {
            let share = f64::from(seconds) / f64::from(self.seconds_to_start);
            self.start_multiplier = (f64::from(self.start_multiplier) + share) as f32;
        } else {
            self.start_multiplier = 1.0;
        }
        evaluate(&self.start_curve, self.start_multiplier)
    }
}

impl Script for Spin {
    fn update(&mut self, moment: &mut Moment) {
        let own = moment.local();
        let rotation = self.turn(own.rotation, moment.seconds, None);
        moment.write(Local { rotation, ..own });
    }
}
