use sf_physics::math::{Vec3, vec3};
use sf_physics::script::distance;

use super::Script;
use super::follower::clamp;
use crate::level::Moment;

const TURNS_AFTER_SECONDS: f32 = 5.0;
const LENGTH: f32 = 15.0;
const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };
const NOTHING_LEFT: f32 = 0.05;

#[derive(Clone)]
pub struct Lava {
    flow: sf_maps::LavaFlow,
    counter: f32,
    is_on: bool,
    has_started: bool,
    speed: f32,
    from: f32,
    at: f32,
}

impl Lava {
    pub fn new(flow: &sf_maps::LavaFlow) -> Self {
        let (is_on, has_started) = (false, false);
        Self { flow: flow.clone(), counter: TURNS_AFTER_SECONDS, is_on, has_started, speed: 0.0, from: 0.0, at: 0.0 }
    }
}

impl Script for Lava {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
        if self.counter > TURNS_AFTER_SECONDS && (!self.has_started || !self.flow.always_on) {
            self.is_on = !self.is_on;
            self.counter = 0.0;
            self.from = self.flow.target;
            self.flow.target -= 0.5;
            self.speed = 0.0;
            self.has_started = true;
        }
        self.run(moment.seconds);
        let share = ((f64::from(self.at.abs()) - f64::from(self.from.abs())) * 2.0) as f32;
        let source = moment.position(self.flow.source as usize);
        let after = |share: f32| source + DOWN * share * LENGTH;
        let ends = match (self.has_started, self.is_on) {
            (false, _) => [source, source],
            (true, true) => [source, after(share)],
            (true, false) => [after(share), source + DOWN * LENGTH],
        };
        let nodes = [self.flow.start as usize, self.flow.end as usize];
        let [start, end] = [0, 1].map(|at| {
            moment.set_position(nodes[at], ends[at]);
            let there = moment.position(nodes[at]);
            moment.set_position(nodes[at], vec3(there.x, clamp(there.y, -100.0, source.y - 2.0), there.z));
            moment.position(nodes[at])
        });
        let (burning, length) = (self.flow.burning as usize, distance(start, end));
        moment.set_position(burning, (start + end) * 0.5);
        moment.set_scale(burning, vec3(0.5, 1.0, length));
        moment.set_active(burning, length >= NOTHING_LEFT);
    }
}

impl Lava {
    fn run(&mut self, seconds: f32) {
        if self.at > self.flow.target {
            const GAINS: f64 = 0.01_f32 as f64;
            let (seconds, speed) = (f64::from(seconds), f64::from(self.speed));
            self.speed = (speed + (speed * seconds - seconds * GAINS)) as f32;
            let further = f64::from(self.at) + f64::from(self.speed) * 0.5 * seconds;
            self.at = (further as f32).max(self.flow.target);
        }
    }
}
