use sf_physics::math::vec3;
use sf_physics::script::clamp;

use super::{Script, Touch};
use crate::level::State;
use crate::moment::Moment;

#[derive(Clone)]
pub struct PillarHandler {
    value: f32,
    value_cap: f32,
    is_being_stood_on: bool,
    since_stood_on: f32,
    start_position: f32,
    velocity: f32,
    multiplier: f32,
}

impl PillarHandler {
    pub fn start(value: f32, value_cap: f32, is_being_stood_on: bool, multiplier: f32, moment: &Moment) -> Self {
        let start_position = moment.position(moment.node).y;
        Self { value, value_cap, is_being_stood_on, since_stood_on: 1.0, start_position, velocity: 0.0, multiplier }
    }

    fn move_towards_value(&mut self, moment: &mut Moment) {
        let (at, seconds) = (moment.position(moment.node), moment.seconds);
        let missing = f64::from(self.start_position) + f64::from(self.value) - f64::from(at.y);
        self.velocity = (f64::from(self.velocity) + missing * f64::from(seconds) * 20.0) as f32;
        moment.set_position(moment.node, at + vec3(0.0, self.velocity, 0.0) * seconds);
    }

    fn collide(&mut self, moment: &Moment, touch: &Touch) {
        if touch.by_a_person(moment).is_some() && touch.at.y > moment.position(moment.node).y + 5.5 {
            self.since_stood_on = 0.0;
        }
    }
}

impl Script for PillarHandler {
    fn update(&mut self, moment: &mut Moment) {
        self.move_towards_value(moment);
        self.since_stood_on += moment.seconds;
        if self.is_being_stood_on {
            self.since_stood_on = 0.0;
        }
        if self.since_stood_on < 0.1 {
            let sinks = f64::from(moment.seconds) * 1.5 * f64::from(self.multiplier);
            self.value = (f64::from(self.value) - sinks) as f32;
        }
        if self.value_cap != 0.0 {
            self.value = clamp(self.value, self.value_cap, 100.0);
        }
    }

    fn fixed_update(&mut self, _: &mut Moment) {
        self.velocity *= 0.8;
    }

    fn on_collision_enter(&mut self, moment: &mut Moment, touch: &Touch) {
        self.collide(moment, touch);
    }

    fn on_collision_stay(&mut self, moment: &mut Moment, touch: &Touch) {
        self.collide(moment, touch);
    }

    fn get_data(&self) -> Option<State> {
        Some(State::Pillar { value: self.value })
    }

    fn set_data(&mut self, state: State, _: &mut Moment) {
        if let State::Pillar { value } = state {
            self.value = value;
        }
    }
}
