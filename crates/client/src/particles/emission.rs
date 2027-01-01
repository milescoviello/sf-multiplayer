use sf_maps::UnityRandom;
use sf_maps::draw::{Amount, ParticleSystem};

use super::amount;

#[derive(Clone, Copy, Debug)]
pub struct Births {
    pub all: usize,
    pub time: f32,
    pub seconds: f32,
    pub steps_left: f32,
    pub spread: usize,
    pub owed: f32,
    pub due: f32,
}

impl Births {
    pub fn at_once(all: usize, time: f32) -> Self {
        Self { all, time, seconds: 0.0, steps_left: 0.0, spread: 0, owed: 0.0, due: 0.0 }
    }

    pub fn share(&self, birth: usize) -> f32 {
        const NOTHING: f32 = 0.0001;
        let apart = if self.due < NOTHING { 1.0 } else { 1.0 / self.due };
        if birth < self.spread { ((birth as f32 + self.owed) * apart).clamp(0.0, 1.0) } else { 0.0 }
    }
}

#[derive(Clone, Debug)]
pub struct Emission {
    random: UnityRandom,
    pub owed: f32,
}

fn scalar(value: &Amount) -> f32 {
    match value {
        Amount::Constant(value) | Amount::Between { high: value, .. } => *value,
        Amount::Curve { scale, .. } | Amount::BetweenCurves { high_scale: scale, .. } => *scale,
    }
}

pub fn emits_along_the_way(system: &ParticleSystem) -> bool {
    scalar(&system.per_distance) > 0.0
}

impl Emission {
    pub fn new(seed: u32) -> Self {
        Self { random: UnityRandom::new(seed.cast_signed()), owed: 0.0 }
    }

    pub fn owing(self, owed: f32) -> Self {
        Self { owed, ..self }
    }

    pub fn over_time(&mut self, system: &ParticleSystem, [from, to]: [f32; 2], length: f32) -> Births {
        const A_BIT_BEYOND: f32 = 0.0001;
        let share = self.random.value();
        let rate = |time: f32| amount(&system.per_second, time / length, share).max(0.0);
        if from <= to {
            let at_once = self.bursts(system, [from, to], true);
            return self.births(rate(to) * (to - from), at_once, to);
        }
        let at_once = self.bursts(system, [0.0, to], true) + self.bursts(system, [from, length + A_BIT_BEYOND], false);
        self.births(rate(to) * to + rate(length) * (length - from), at_once, to)
    }

    pub fn along_the_way(&mut self, system: &ParticleSystem, speed: f32, [time, seconds, length]: [f32; 3]) -> Births {
        if scalar(&system.per_distance) == 0.0 {
            return Births::at_once(0, time);
        }
        let share = self.random.value();
        let rate = amount(&system.per_distance, time / length, share).max(0.0);
        Births { seconds, ..self.births(rate * seconds * speed, 0, time) }
    }

    fn births(&mut self, due: f32, at_once: i32, time: f32) -> Births {
        let owed = self.owed + due;
        self.owed = owed - owed.floor();
        let spread = owed.floor() as usize;
        let all = spread + at_once.max(0) as usize;
        Births { spread, owed: self.owed, due, ..Births::at_once(all, time) }
    }

    fn bursts(&mut self, system: &ParticleSystem, [from, to]: [f32; 2], goes_straight: bool) -> i32 {
        let mut found = 0;
        for burst in &system.bursts {
            let cycle = |time: f32| (time - burst.at) / burst.every;
            let is_first = from <= burst.at && burst.at < to;
            let has_more = burst.cycles == 0 || cycle(from) < (burst.cycles - 1) as f32;
            let comes_again = goes_straight && burst.cycles != 1 && burst.at < from && has_more;
            if is_first || (comes_again && (cycle(from) as i32) < cycle(to) as i32) {
                found += self.random.range(burst.least, burst.most + 1);
            }
        }
        found
    }
}
