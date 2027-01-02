use glam::{Affine3A, Vec3};
use sf_maps::draw::{Amount, ParticleSystem};

use super::emission::{Births, emits_along_the_way};
use super::random::{LANES, Module, drawn, drawn_per_axis};
use super::{Cradle, Dice, Emitter, FIXED_STEP, Particle, bury, next_step, per_axis, turns};

struct Batch {
    births: Births,
    passed: f32,
}

struct Waiting {
    dice: std::rc::Rc<Dice>,
    lane: usize,
    time: f32,
    left: f32,
}

/// The engine knows the whole way of such particles by a formula and warms the system up with it.
pub fn has_a_formula(system: &ParticleSystem) -> bool {
    let is_even = |value: &Amount| matches!(value, Amount::Constant(_) | Amount::Between { .. });
    let moves_evenly = [&system.velocity.as_ref().map(|(toward, _)| toward), &system.rotation_over_life.as_ref()];
    !system.in_world
        && !emits_along_the_way(system)
        && matches!(system.gravity, Amount::Constant(_))
        && moves_evenly.into_iter().flatten().all(|own| own.axes.iter().all(is_even))
        && system.force.is_none()
        && system.external_forces.is_none()
        && system.noise.is_none()
        && system.limit.is_none()
        && system.collision.is_none()
        && system.strips.is_none()
        && system.others.is_empty()
}

impl Emitter {
    pub(super) fn warm_up_at_once(&mut self, seconds: f32) {
        let batches = self.batches(seconds);
        let waiting = self.waiting(&batches);
        let cradle = Cradle { frame: Affine3A::IDENTITY, moves: Vec3::ZERO, is_in_world: false };
        for four in waiting.chunks(LANES) {
            let starts = self.starts();
            for (place, own) in four.iter().enumerate() {
                let start = starts.map(|starts| starts[place]);
                let mut particle = self.born(&own.dice, own.lane, start, (own.time, &cradle));
                self.carry(&mut particle, own);
                self.particles.push(particle);
            }
        }
        bury(&mut self.particles, 0, LANES);
    }

    fn batches(&mut self, seconds: f32) -> Vec<Batch> {
        let most = self.system.most.max(0) as usize;
        let (mut batches, mut all) = (Vec::<Batch>::new(), 0);
        let (mut left, mut step, length) = (seconds, FIXED_STEP, self.system.seconds);
        while step <= left {
            step = next_step([step, FIXED_STEP], left, length);
            let before = self.time;
            self.pass(step);
            for batch in &mut batches {
                batch.passed += step;
            }
            if self.system.emits {
                let births = self.emission.over_time(&self.system, [before, self.time], length);
                let count = births.all.min(most - all);
                all += count;
                batches.push(Batch { births: Births { all: count, seconds: step, ..births }, passed: 0.0 });
            }
            left -= step;
        }
        batches
    }

    /// The engine draws the lifetimes of four first, and leaves the other dice alone when all of them are dead by now.
    fn waiting(&mut self, batches: &[Batch]) -> Vec<Waiting> {
        let mut waiting = Vec::new();
        for Batch { births, passed } in batches {
            let time = births.time / self.system.seconds;
            for from in (0..births.all).step_by(LANES) {
                let lifetimes = self.first_values.values();
                let left: [f32; LANES] = std::array::from_fn(|lane| {
                    self.lifetime(time, lifetimes[lane]) - passed - births.share(from + lane) * births.seconds
                });
                if left.iter().all(|left| *left <= 0.0) {
                    continue;
                }
                let seeds = self.first_values.seeds();
                let dice = std::rc::Rc::new(self.dice_for(seeds, lifetimes));
                let lanes = 0..LANES.min(births.all - from);
                waiting.extend(lanes.map(|lane| Waiting { dice: dice.clone(), lane, time, left: left[lane] }));
            }
        }
        waiting
    }

    fn carry(&self, particle: &mut Particle, own: &Waiting) {
        let age = self.lifetime(own.time, own.dice.lifetimes[own.lane]) - own.left;
        let pull = self.pull();
        let falls = pull.falls * pull.by * age;
        particle.position += particle.velocity * age + falls * (age * 0.5);
        particle.velocity += falls;
        particle.moving = particle.velocity;
        if let Some((toward, is_in_the_world)) = &self.system.velocity {
            let toward = per_axis(toward, 0.0, drawn_per_axis(particle.seed, Module::Velocity));
            let carried = self.directed(toward, *is_in_the_world);
            particle.position += carried * age;
            particle.moving += carried;
        }
        if let Some(turning) = &self.system.rotation_over_life {
            particle.rotation += turns(turning, 0.0, [drawn(particle.seed, Module::Rotation); 3]) * age;
        }
        particle.percent = (1.0 - particle.one_over_lifetime * own.left) * Particle::WHOLE_LIFE;
    }
}
