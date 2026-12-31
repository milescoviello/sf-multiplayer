use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{clamp, distance, lerp};

use super::Script;
use crate::moment::Moment;

const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };

#[derive(Clone)]
pub struct LavaFlow {
    own: sf_maps::LavaFlow,
    counter: f32,
    is_on: bool,
    speed: f32,
    current_start: f32,
    texture_offset: f32,
    has_started: bool,
}

pub fn fade_the_sound_of_lava(volume: f32, wanted: f32, seconds: f32) -> f32 {
    const PER_SECOND: f32 = 3.0;
    lerp(volume, wanted, seconds * PER_SECOND)
}

impl LavaFlow {
    pub fn start(own: &sf_maps::LavaFlow) -> Self {
        let (is_on, has_started) = (false, false);
        let own = own.clone();
        Self { own, counter: 5.0, is_on, speed: 0.0, current_start: 0.0, texture_offset: 0.0, has_started }
    }

    fn run(&mut self, seconds: f32) {
        const GAINS: f64 = 0.01_f32 as f64;
        let current_x = self.texture_offset;
        if current_x > self.own.target {
            let (seconds, speed) = (f64::from(seconds), f64::from(self.speed));
            self.speed = (speed + (-seconds * GAINS + speed * seconds)) as f32;
            self.texture_offset = (f64::from(current_x) + f64::from(self.speed) * 0.5 * seconds) as f32;
            if self.texture_offset < self.own.target {
                self.texture_offset = self.own.target;
            }
        }
    }
}

impl Script for LavaFlow {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
        if self.counter > 5.0 && (!self.has_started || !self.own.always_on) {
            self.is_on = !self.is_on;
            self.counter = 0.0;
            self.current_start = self.own.target;
            self.own.target -= 0.5;
            self.speed = 0.0;
            self.has_started = true;
        }
        self.run(moment.seconds);
        moment.look().texture_offset = Some(self.texture_offset);
        let since_start = f64::from(self.texture_offset.abs()) - f64::from(self.current_start.abs());
        let percentage_complete = (since_start * 2.0) as f32;
        let [start_cube, end_cube, start_point, damage_cube] =
            [self.own.start, self.own.end, self.own.source, self.own.burning].map(|node| node as usize);
        let source = moment.position(start_point);
        let reached = source + DOWN * percentage_complete * 15.0;
        let (start, end) = match (self.has_started, self.is_on) {
            (false, _) => (source, source),
            (true, true) => (source, reached),
            (true, false) => (reached, source + DOWN * 15.0),
        };
        moment.set_position(start_cube, start);
        moment.set_position(end_cube, end);
        for cube in [start_cube, end_cube] {
            let at = moment.position(cube);
            let highest = moment.position(start_point).y - 2.0;
            moment.set_position(cube, vec3(at.x, clamp(at.y, -100.0, highest), at.z));
        }
        let (start, end) = (moment.position(start_cube), moment.position(end_cube));
        let length = distance(start, end);
        moment.set_position(damage_cube, (start + end) * 0.5);
        moment.set_scale(damage_cube, vec3(0.5, 1.0, length));
        let is_there = length >= 0.05;
        moment.set_active(damage_cube, is_there);
        moment.look().fades_to_volume = Some(if is_there { 0.5 } else { 0.0 });
    }
}
