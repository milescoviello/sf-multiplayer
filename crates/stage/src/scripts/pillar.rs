use sf_physics::math::vec3;

use super::follower::clamp;
use super::{Script, Touch};
use crate::level::{Moment, State};

const TOP: f32 = 5.5;
const STOOD_ON_FOR_SECONDS: f32 = 0.1;

#[derive(Clone)]
pub struct Pillar {
    value: f32,
    lowest: f32,
    multiplier: f32,
    start: f32,
    velocity: f32,
    is_stood_on: bool,
    since_stood_on: f32,
}

impl Pillar {
    pub fn new(value: f32, lowest: f32, is_stood_on: bool, multiplier: f32, moment: &Moment) -> Self {
        let start = moment.position(moment.node).y;
        Self { value, lowest, multiplier, start, velocity: 0.0, is_stood_on, since_stood_on: 1.0 }
    }
}

impl Script for Pillar {
    fn before_the_step(&mut self, _: &mut Moment) {
        self.velocity *= 0.8;
    }

    fn update(&mut self, moment: &mut Moment) {
        let (at, seconds) = (moment.position(moment.node), moment.seconds);
        let missing = f64::from(self.start) + f64::from(self.value) - f64::from(at.y);
        self.velocity = (f64::from(self.velocity) + missing * f64::from(seconds) * 20.0) as f32;
        moment.set_position(moment.node, at + vec3(0.0, self.velocity, 0.0) * seconds);
        self.since_stood_on = if self.is_stood_on { 0.0 } else { self.since_stood_on + seconds };
        if self.since_stood_on < STOOD_ON_FOR_SECONDS {
            let sinks = f64::from(seconds) * 1.5 * f64::from(self.multiplier);
            self.value = (f64::from(self.value) - sinks) as f32;
        }
        if self.lowest != 0.0 {
            self.value = clamp(self.value, self.lowest, 100.0);
        }
    }

    fn state(&self) -> Option<State> {
        Some(State::Pillar { value: self.value })
    }

    fn follow_the_host(&mut self, state: State) {
        if let State::Pillar { value } = state {
            self.value = value;
        }
    }

    fn touched(&mut self, moment: &mut Moment, touch: &Touch) {
        if touch.by_a_person(moment).is_some() && touch.at.y > moment.position(moment.node).y + TOP {
            self.since_stood_on = 0.0;
        }
    }
}
