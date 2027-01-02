use std::collections::VecDeque;

use glam::{Affine3A, EulerRot, Quat, Vec3};
use sf_maps::draw::{Amount, Limit, ParticleSystem, PerAxis, Tint};
use sf_maps::{UnityRandom, evaluate};
use sf_physics::unity::reciprocal;

use births::{Start, directed, starts};
use colors::{Color, OverLife};
use emission::{Births, Emission, emits_along_the_way};
use offspring::{Brood, Conceived};
use random::{LANES, Lanes, Module, drawn, drawn_per_axis};
use strips::Left;

mod at_once;
mod births;
mod bounces;
mod collisions;
mod colors;
mod emission;
mod noise;
mod offspring;
mod random;
mod strips;

pub use collisions::Obstacles;

const LONGEST_STEP: f32 = 0.03;
const FIXED_STEP: f32 = 0.01666;
const SHORTEST_LIFE: f32 = 1e-5;
const FRAMES_PER_SECOND: f32 = 30.0;
const HIERARCHY: i32 = 0;
const LOCAL: i32 = 1;

#[derive(Clone, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub moving: Vec3,
    came_by: Vec3,
    percent: f32,
    one_over_lifetime: f32,
    start_size: Vec3,
    start_color: Color,
    pub rotation: Vec3,
    spins_around: Vec3,
    seed: u32,
    owed_to_offspring: Vec<f32>,
    strip: VecDeque<Left>,
}

#[derive(Clone, Copy, Debug)]
pub struct Tails {
    pub by_size: f32,
    pub by_speed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub gravity: f32,
    pub wind: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Carrier {
    pub at: Vec3,
    pub speed: Vec3,
}

#[derive(Clone, Debug)]
pub struct Emitter {
    system: ParticleSystem,
    color_over_life: Option<OverLife>,
    color_of_strips: Option<OverLife>,
    own_scale: Vec3,
    world: Affine3A,
    scale: Vec3,
    turn: Quat,
    shape_scale: Vec3,
    air: Air,
    field: Vec3,
    scrolled: f32,
    strips_time: f32,
    seeds: UnityRandom,
    seed: u32,
    first_values: Lanes,
    places: Lanes,
    bounces: Lanes,
    emission: Emission,
    time: f32,
    waits: f32,
    waits_for_a_step: f32,
    came_from: Vec3,
    hangs_on: Option<Carrier>,
    hung_at: Option<Vec3>,
    moves: Vec3,
    has_just_started: bool,
    broods: Vec<Brood>,
    conceived: Vec<Conceived>,
    is_on: bool,
    playing: bool,
    is_cold: bool,
    pub particles: Vec<Particle>,
}

fn mix(low: f32, high: f32, share: f32) -> f32 {
    low + (high - low) * share
}

fn amount(value: &Amount, time: f32, share: f32) -> f32 {
    match value {
        Amount::Constant(value) => *value,
        Amount::Curve { scale, curve } => scale * evaluate(curve, time),
        Amount::BetweenCurves { low_scale, high_scale, low, high } => {
            mix(low_scale * evaluate(low, time), high_scale * evaluate(high, time), share)
        }
        Amount::Between { low, high } => mix(*low, *high, share),
    }
}

fn largest(value: &Amount) -> f32 {
    match value {
        Amount::Constant(value) | Amount::Between { high: value, .. } => *value,
        Amount::Curve { .. } | Amount::BetweenCurves { .. } => {
            (0..=100).map(|part| amount(value, part as f32 / 100.0, 1.0)).fold(f32::MIN, f32::max)
        }
    }
}

fn shares_per_axis(random: &mut Lanes, separate: bool, others: [usize; 2]) -> [[f32; 3]; LANES] {
    let mut shares = [random.values(); 3];
    if separate {
        for axis in others {
            shares[axis] = random.values();
        }
    }
    std::array::from_fn(|lane| std::array::from_fn(|axis| shares[axis][lane]))
}

fn per_axis(value: &PerAxis, time: f32, shares: [f32; 3]) -> Vec3 {
    let [x, y, z] = &value.axes;
    if value.separate {
        Vec3::new(amount(x, time, shares[0]), amount(y, time, shares[1]), amount(z, time, shares[2]))
    } else {
        Vec3::splat(amount(x, time, shares[0]))
    }
}

fn turns(value: &PerAxis, time: f32, shares: [f32; 3]) -> Vec3 {
    let [_, _, only] = &value.axes;
    if value.separate { per_axis(value, time, shares) } else { Vec3::Z * amount(only, time, shares[2]) }
}

pub fn moves(by: Vec3) -> bool {
    const HARDLY: f32 = 1e-5;
    by.length_squared() > HARDLY
}

fn across(ways: [Vec3; 2]) -> Vec3 {
    const HARDLY_LONG: f32 = 0.01;
    let mut found = ways.into_iter().map(|way| Vec3::Z.cross(way));
    found.find(|axis| axis.length_squared() > HARDLY_LONG).map_or(Vec3::Y, Vec3::normalize)
}

impl Particle {
    const WHOLE_LIFE: f32 = 100.0;

    pub fn life(&self) -> f32 {
        self.percent * 0.01
    }

    fn lifetime(&self) -> f32 {
        1.0 / self.one_over_lifetime
    }

    fn age(&self) -> f32 {
        self.life() / self.one_over_lifetime
    }

    fn grow_older(&mut self, step: f32) {
        self.percent += self.one_over_lifetime * step * Self::WHOLE_LIFE;
    }

    fn is_over(&self) -> bool {
        self.percent > Self::WHOLE_LIFE
    }
}

fn next_step([step, usual]: [f32; 2], behind: f32, length: f32) -> f32 {
    const FAR_BEHIND: f32 = 10.0;
    const BEHIND: f32 = 5.0;
    const LARGE_STEP: f32 = 0.2;
    if behind <= BEHIND {
        usual
    } else if behind > FAR_BEHIND && step <= 1.0 {
        length.min(1.0)
    } else if behind <= FAR_BEHIND && step <= LARGE_STEP {
        length.min(LARGE_STEP)
    } else {
        step
    }
}

/// The last of all takes the place of a dead one, and the engine looks for the dead among `at_once` from the back.
fn bury(particles: &mut Vec<Particle>, first: usize, at_once: usize) {
    let mut from = first;
    while from < particles.len() {
        let (to, living) = (particles.len().min(from + at_once), particles.len());
        for place in (from..to).rev() {
            if particles[place].is_over() {
                particles.swap_remove(place);
            }
        }
        if particles.len() == living {
            from += at_once;
        }
    }
}

struct Dice {
    seeds: [u32; LANES],
    lifetimes: [f32; LANES],
    sizes: [[f32; 3]; LANES],
    turned: [[f32; 3]; LANES],
    dyed: [f32; LANES],
}

struct Cradle {
    frame: Affine3A,
    moves: Vec3,
    is_in_world: bool,
}

#[derive(Clone, Copy, Debug)]
struct Pull {
    falls: Vec3,
    by: f32,
    blown: Vec3,
}

impl Emitter {
    pub fn new(system: ParticleSystem, node: Affine3A, own_scale: Vec3, air: Air, seed: u32) -> Self {
        let random_seed = system.random_seed;
        let mut emitter = Self {
            color_over_life: system.color_over_life.as_ref().map(OverLife::of),
            color_of_strips: system.strips.as_ref().map(|strips| OverLife::of(&strips.color_over_life)),
            system,
            own_scale,
            world: Affine3A::IDENTITY,
            scale: Vec3::ONE,
            turn: Quat::IDENTITY,
            shape_scale: Vec3::ONE,
            air,
            field: Vec3::ZERO,
            scrolled: 0.0,
            strips_time: 0.0,
            seeds: UnityRandom::new(seed.cast_signed()),
            seed: random_seed,
            first_values: Lanes::new(0),
            places: Lanes::new(0),
            bounces: Lanes::new(0),
            emission: Emission::new(0),
            time: 0.0,
            waits: 0.0,
            waits_for_a_step: 0.0,
            came_from: node.translation.into(),
            hangs_on: None,
            hung_at: None,
            moves: Vec3::ZERO,
            has_just_started: false,
            broods: Vec::new(),
            conceived: Vec::new(),
            is_on: true,
            playing: false,
            is_cold: false,
            particles: Vec::new(),
        };
        emitter.follow(node);
        emitter.start_over();
        emitter.awake();
        emitter
    }

    fn awake(&mut self) {
        if self.system.plays_on_awake {
            self.play();
        }
    }

    fn start_over(&mut self) {
        let lanes = Lanes::new(self.seed);
        (self.first_values, self.places, self.bounces) = (lanes.clone(), lanes.clone(), lanes);
        self.emission = Emission::new(self.seed);
        (self.field, self.scrolled) = (noise::field_of(self.seed), 0.0);
        (self.time, self.waits, self.waits_for_a_step) = (0.0, 0.0, 0.0);
        self.has_just_started = true;
    }

    /// Whoever starts prewarmed has lived as long as its oldest particle. The engine takes that time in large steps at
    /// first, and a step as long as the whole system emits nothing.
    fn prewarm(&mut self, obstacles: &Obstacles) {
        const A_BIT_MORE: f32 = 0.0001;
        const SLOWEST: f32 = 0.001;
        let lived = largest(&self.system.start_lifetime);
        let length = self.system.seconds;
        let begins = (lived / length).ceil() * length - lived;
        let ends = lived + begins;
        let mut now = begins;
        while now + A_BIT_MORE < ends {
            let next = now + FIXED_STEP;
            if self.system.emits {
                self.emission.along_the_way(&self.system, 0.0, [next % length, FIXED_STEP, length]);
                self.emission.over_time(&self.system, [now % length, next % length], length);
            }
            now = next;
        }
        let owed = 1.0 - self.emission.owed + A_BIT_MORE;
        self.start_over();
        (self.time, self.emission.owed, self.playing) = (begins % length, owed, true);
        let seconds = lived / self.system.speed.max(SLOWEST);
        if at_once::has_a_formula(&self.system) {
            self.warm_up_at_once(seconds * self.system.speed.max(0.0));
        } else {
            self.update(seconds, Some(FIXED_STEP), obstacles);
        }
    }

    pub fn switch(&mut self, is_on: bool) {
        if std::mem::replace(&mut self.is_on, is_on) == is_on {
            return;
        }
        self.stop();
        if is_on {
            self.awake();
        }
    }

    pub fn hang_on(&mut self, body: Option<Carrier>) {
        self.hangs_on = body;
    }

    pub fn follow(&mut self, node: Affine3A) {
        let (whole_scale, turn, place) = node.to_scale_rotation_translation();
        self.turn = if turn.is_finite() { turn } else { self.turn };
        let (scale, shape_scale) = match self.system.scaling {
            HIERARCHY => (whole_scale, Vec3::ONE),
            LOCAL => (self.own_scale, Vec3::ONE),
            _ => (Vec3::ONE, whole_scale),
        };
        self.world = Affine3A::from_scale_rotation_translation(scale, self.turn, place);
        (self.scale, self.shape_scale) = (scale, shape_scale);
    }

    /// The engine plays a system once more to prewarm it, and both times draw a seed.
    pub fn play(&mut self) {
        self.seeds.skip(usize::from(self.is_prewarmed()));
        let drawn = self.seeds.next_state();
        self.play_from(if self.system.use_auto_random_seed { drawn } else { self.system.random_seed });
    }

    fn is_prewarmed(&self) -> bool {
        self.system.prewarmed && self.system.loops
    }

    fn play_from(&mut self, seed: u32) {
        self.seed = seed;
        self.start_over();
        self.is_cold = self.is_prewarmed();
        if self.system.collision.is_none() {
            self.warm_up(&Obstacles::default());
        }
        self.waits = self.delay();
        self.playing = true;
    }

    fn delay(&self) -> f32 {
        amount(&self.system.delay, 0.0, UnityRandom::new(self.seed.cast_signed()).value())
    }

    pub fn warm_up(&mut self, obstacles: &Obstacles) {
        if !self.is_on || !std::mem::take(&mut self.is_cold) {
            return;
        }
        self.particles.clear();
        self.prewarm(obstacles);
        self.start_over();
        self.waits = self.delay();
    }

    pub fn is_cold(&self) -> bool {
        self.is_on && self.is_cold
    }

    pub fn keep_playing(&mut self) {
        if self.is_on && !self.playing {
            self.play();
        }
    }

    pub fn stop_emitting(&mut self) {
        self.playing = false;
    }

    pub fn stop(&mut self) {
        (self.playing, self.is_cold) = (false, false);
        self.particles.clear();
    }

    pub fn set_color(&mut self, color: [f32; 4]) {
        self.system.start_color = Tint::Color(color);
    }

    pub fn set_start_rotation_x(&mut self, turn: f32) {
        self.system.start_rotation.axes[0] = Amount::Constant(turn);
    }

    pub fn set_top_speed(&mut self, speed: f32) {
        match &mut self.system.start_speed {
            Amount::Constant(top) | Amount::Between { high: top, .. } => *top = speed,
            Amount::Curve { scale, .. } => *scale = speed,
            Amount::BetweenCurves { high_scale, .. } => *high_scale = speed,
        }
    }

    pub fn set_emission_rate(&mut self, per_second: f32) {
        self.system.per_second = Amount::Constant(per_second);
    }

    pub fn let_emit(&mut self, emits: bool) {
        self.system.emits = emits;
    }

    pub fn spray(&mut self, particles: u32) {
        self.start(Births::at_once(particles as usize, self.time));
    }

    pub fn step(&mut self, seconds: f32, wind: Vec3, obstacles: &Obstacles) {
        self.air.wind = wind;
        self.warm_up(obstacles);
        if self.is_on {
            self.update(seconds, None, obstacles);
        }
    }

    fn update(&mut self, seconds: f32, usual_step: Option<f32>, obstacles: &Obstacles) {
        const HARDLY_ANY: f32 = 0.0001;
        const TOO_SHORT: f32 = 1e-5;
        let now = Vec3::from(self.world.translation);
        let hung_at = std::mem::replace(&mut self.hung_at, self.hangs_on.map(|body| body.at));
        let before = std::mem::replace(&mut self.came_from, now);
        let has_just_started = std::mem::take(&mut self.has_just_started);
        let before = if has_just_started { now } else { before };
        if seconds > HARDLY_ANY {
            self.moves = match self.hangs_on {
                _ if !self.system.in_world => Vec3::ZERO,
                Some(Carrier { at, speed }) => {
                    let hung_at = hung_at.filter(|_| !has_just_started).unwrap_or(at);
                    ((hung_at - before) - (at - now)) / seconds + speed
                }
                None => (now - before) / seconds,
            };
        }
        let seconds = seconds * self.system.speed.max(0.0);
        let shortened = || if seconds > LONGEST_STEP { seconds / (seconds / LONGEST_STEP).ceil() } else { seconds };
        let usual_step = usual_step.unwrap_or_else(shortened);
        if usual_step < TOO_SHORT {
            return;
        }
        let waited = self.waits_for_a_step;
        self.waits_for_a_step += seconds;
        if self.playing && self.system.emits && emits_along_the_way(&self.system) {
            let (reached, length) = (self.time + (seconds + waited), self.system.seconds);
            let time = if self.system.loops { reached % length } else { reached.min(length) };
            let births = self.emission.along_the_way(&self.system, self.moves.length(), [time, seconds, length]);
            self.start(births);
        }
        self.go_on(usual_step, obstacles);
    }

    pub fn size(&self, particle: &Particle) -> Vec3 {
        let Some(over_life) = &self.system.size_over_life else { return particle.start_size };
        particle.start_size * per_axis(over_life, particle.life(), [drawn(particle.seed, Module::Size); 3])
    }

    pub fn turned(&self, particle: &Particle) -> Quat {
        let [x, y, z] = particle.rotation.to_array();
        let over_life = self.system.rotation_over_life.as_ref();
        if self.system.start_rotation.separate || over_life.is_some_and(|turning| turning.separate) {
            Quat::from_euler(EulerRot::YXZ, y, x, z)
        } else {
            Quat::from_axis_angle(particle.spins_around, z)
        }
    }

    pub fn color(&self, particle: &Particle) -> [f32; 4] {
        colors::in_shares(self.color_in_bytes(particle))
    }

    fn color_in_bytes(&self, particle: &Particle) -> Color {
        let Some(over_life) = &self.color_over_life else { return particle.start_color };
        let color = over_life.at(particle.life(), drawn(particle.seed, Module::Color));
        colors::multiplied(particle.start_color, color)
    }

    /// The engine draws all sparks of a system as one, by the middle of the box around them in the system's own space. It
    /// counts their tails as if they still had the size they were born with.
    pub fn middle(&self, tails: Option<Tails>) -> Vec3 {
        let tail = |particle: &Particle| {
            let Tails { by_size, by_speed } = tails?;
            let per_speed = if moves(particle.moving) { particle.moving.length_recip() } else { 0.0 };
            Some(particle.position - particle.moving * (per_speed * by_size * particle.start_size.x + by_speed))
        };
        let oldest = |particle: &Particle| particle.strip.front().map(|left| left.at);
        let places = self.particles.iter().flat_map(|own| [Some(own.position), tail(own), oldest(own)]).flatten();
        let around = |(low, high): (Vec3, Vec3), at: Vec3| (low.min(at), high.max(at));
        let (low, high) = places.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), around);
        self.placed().transform_point3((low + high) / 2.0)
    }

    pub fn turn(&self) -> Quat {
        self.turn
    }

    pub fn scale(&self) -> Vec3 {
        self.scale
    }

    pub fn placed(&self) -> Affine3A {
        if self.system.in_world { Affine3A::IDENTITY } else { self.world }
    }

    fn go_on(&mut self, usual_step: f32, obstacles: &Obstacles) {
        let length = self.system.seconds;
        let mut step = usual_step;
        while step <= self.waits_for_a_step {
            step = next_step([step, usual_step], self.waits_for_a_step, length);
            let before = self.time;
            if self.waits == 0.0 {
                self.pass(step);
            }
            let steps_left = (self.waits_for_a_step / step - 1.0).max(0.0);
            self.advance(0, step);
            self.conceive(0, |_| step);
            self.collide(obstacles);
            self.leave_strips(step);
            let mut emits_for = step;
            if before == 0.0 && self.waits > 0.0 {
                let left = self.waits - step;
                (emits_for, self.waits) = ((-left).max(0.0), left.max(0.0));
            }
            if self.playing && self.system.emits && emits_for > 0.0 {
                let births = self.emission.over_time(&self.system, [before, self.time], length);
                self.start(Births { seconds: emits_for, steps_left, ..births });
            }
            self.playing &= self.system.loops || self.time < length;
            self.waits_for_a_step -= step;
        }
    }

    fn pass(&mut self, step: f32) {
        self.time += step;
        if !self.system.loops {
            self.time = self.time.min(self.system.seconds);
        } else if self.time > self.system.seconds {
            self.time -= self.system.seconds;
        }
    }

    fn start(&mut self, births: Births) {
        let (frame, moves) =
            if self.system.in_world { (self.world, self.moves) } else { (Affine3A::IDENTITY, Vec3::ZERO) };
        let first = self.bear(&births, &Cradle { frame, moves, is_in_world: self.system.in_world });
        self.set_out(first, &births, moves);
        self.join(first);
    }

    /// Four are always born side by side, and where that leaves places before them the last ones move there.
    fn join(&mut self, first: usize) {
        let free = first.next_multiple_of(LANES) - first;
        let born = &mut self.particles[first..];
        born.rotate_right(free.min(born.len()));
    }

    fn bear(&mut self, births: &Births, cradle: &Cradle) -> usize {
        let first = self.particles.len();
        let count = births.all.min((self.system.most.max(0) as usize).saturating_sub(first));
        let time = births.time / self.system.seconds;
        for born in (0..count).step_by(LANES) {
            let four = self.four(time, cradle);
            self.particles.extend(four.into_iter().take(count - born));
        }
        first
    }

    fn four(&mut self, time: f32, cradle: &Cradle) -> [Particle; LANES] {
        let seeds = self.first_values.seeds();
        let lifetimes = self.first_values.values();
        let dice = self.dice_for(seeds, lifetimes);
        let starts = self.starts();
        std::array::from_fn(|lane| self.born(&dice, lane, starts.map(|starts| starts[lane]), (time, cradle)))
    }

    fn dice_for(&mut self, seeds: [u32; LANES], lifetimes: [f32; LANES]) -> Dice {
        let (own, random) = (&self.system, &mut self.first_values);
        let sizes = shares_per_axis(random, own.start_size.separate, [1, 2]);
        let turned = shares_per_axis(random, own.start_rotation.separate, [0, 1]);
        Dice { seeds, lifetimes, sizes, turned, dyed: random.values() }
    }

    fn starts(&mut self) -> Option<[Start; LANES]> {
        self.system.shape.as_ref().map(|shape| starts(shape, &mut self.places))
    }

    fn born(&self, dice: &Dice, lane: usize, start: Option<Start>, (time, cradle): (f32, &Cradle)) -> Particle {
        let own = &self.system;
        let seed = dice.seeds[lane];
        let forward = directed(cradle.frame.z_axis.into()).unwrap_or(Vec3::ZERO);
        let (position, mut velocity, spins_around) = match start {
            None => (cradle.frame.translation.into(), forward, Vec3::Z),
            Some(Start { place, toward }) => {
                let place = place * self.shape_scale;
                let velocity = cradle.frame.transform_vector3(toward * forward.length());
                (cradle.frame.transform_point3(place), velocity, across([toward, place]))
            }
        };
        velocity *= amount(&own.start_speed, time, drawn(seed, Module::StartSpeed));
        if let (true, Some(inherited)) = (cradle.is_in_world, &own.inherited_velocity) {
            velocity += cradle.moves * amount(inherited, time, drawn(seed, Module::EmitterVelocity));
        }
        let is_flipped = drawn(seed, Module::FlippedRotation) <= own.flipped_rotation;
        let rotation = turns(&own.start_rotation, time, dice.turned[lane]);
        Particle {
            position,
            velocity,
            moving: velocity,
            came_by: Vec3::ZERO,
            percent: 0.0,
            one_over_lifetime: reciprocal(self.lifetime(time, dice.lifetimes[lane])),
            start_size: per_axis(&own.start_size, time, dice.sizes[lane]).max(Vec3::ZERO),
            start_color: colors::at_birth(&own.start_color, time, dice.dyed[lane]),
            rotation: if is_flipped { -rotation } else { rotation },
            spins_around,
            seed,
            owed_to_offspring: Vec::new(),
            strip: VecDeque::new(),
        }
    }

    fn lifetime(&self, time: f32, share: f32) -> f32 {
        amount(&self.system.start_lifetime, time, share).max(SHORTEST_LIFE)
    }

    /// The engine's noise always begins at the first particle, so those born beside others have none yet, and the first
    /// four of all have it once more.
    fn set_out(&mut self, first: usize, births: &Births, moves: Vec3) {
        let pull = self.pull();
        let mut particles = std::mem::take(&mut self.particles);
        for from in (first..particles.len()).step_by(LANES) {
            for index in from..particles.len().min(from + LANES) {
                let share = births.share(index - first);
                let particle = &mut particles[index];
                let noise = if from == 0 { self.noise_at(particle) } else { Vec3::ZERO };
                particle.position -= moves * ((share + births.steps_left) * births.seconds);
                self.move_a_particle(particle, share * births.seconds, pull, noise);
                particle.came_by = Vec3::ZERO;
            }
            if from > 0 {
                let oldest = if first > 0 { first } else { particles.len() };
                for particle in &mut particles[..oldest.min(LANES)] {
                    particle.moving += self.noise_at(particle);
                }
            }
        }
        self.particles = particles;
        self.conceive(first, |birth| births.share(birth) * births.seconds);
        bury(&mut self.particles, first, 1);
    }

    /// The engine keeps some directions in the world and some in the object, and particles live in either of them.
    fn directed(&self, toward: Vec3, is_in_the_world: bool) -> Vec3 {
        match (self.system.in_world, is_in_the_world) {
            (true, false) => self.world.matrix3 * toward,
            (false, true) => self.world.matrix3.inverse() * toward,
            _ => toward,
        }
    }

    fn pull(&self) -> Pull {
        let time = self.time / self.system.seconds;
        let falls = self.directed(Vec3::Y * self.air.gravity, true);
        let blown = self.directed(self.air.wind * self.system.external_forces.unwrap_or_default(), true);
        Pull { falls, by: amount(&self.system.gravity, time, 1.0), blown }
    }

    fn advance(&mut self, first: usize, step: f32) {
        if first == self.particles.len() {
            return;
        }
        let pull = self.pull();
        let time = self.time / self.system.seconds;
        self.scrolled += self.system.noise.as_ref().map_or(0.0, |noise| amount(&noise.scroll, time, 1.0) * step);
        let mut particles = std::mem::take(&mut self.particles);
        for particle in &mut particles[first..] {
            let noise = self.noise_at(particle);
            self.move_a_particle(particle, step, pull, noise);
        }
        bury(&mut particles, first, LANES);
        self.particles = particles;
    }

    fn noise_at(&self, particle: &Particle) -> Vec3 {
        let Some(noise) = &self.system.noise else { return Vec3::ZERO };
        let damping = if noise.damping { reciprocal(noise.frequency) } else { 1.0 };
        let share = drawn(particle.seed, Module::Noise);
        let strength = per_axis(&noise.strength, particle.life(), [share; 3]) * damping;
        noise::flow(noise, self.field, particle.position, self.scrolled) * strength
    }

    fn move_a_particle(&self, particle: &mut Particle, step: f32, pull: Pull, noise: Vec3) {
        let system = &self.system;
        let (life, seed) = (particle.life(), particle.seed);
        let through_life = |given: &Option<(PerAxis, bool)>, module: Module| {
            let (toward, is_in_the_world) = given.as_ref()?;
            Some(self.directed(per_axis(toward, life, drawn_per_axis(seed, module)), *is_in_the_world))
        };
        let mut carried = through_life(&system.velocity, Module::Velocity).unwrap_or_default();
        carried += noise;
        particle.velocity += pull.falls * (step * pull.by);
        particle.velocity += through_life(&system.force, Module::Force).unwrap_or_default() * step;
        particle.velocity += pull.blown * step;
        if let Some(limit) = &system.limit {
            let share = drawn(seed, Module::Limit);
            particle.velocity = held_back(particle.velocity + carried, limit, life, share, step) - carried;
        }
        particle.moving = particle.velocity + carried;
        particle.came_by = particle.moving * step;
        particle.position += particle.came_by;
        particle.grow_older(step);
        if let Some(turning) = &system.rotation_over_life {
            particle.rotation += turns(turning, life, [drawn(seed, Module::Rotation); 3]) * step;
        }
    }
}

fn held_back(moving: Vec3, limit: &Limit, life: f32, share: f32, step: f32) -> Vec3 {
    let Some(toward) = directed(moving) else { return Vec3::ZERO };
    let (speed, most) = (moving.length(), amount(&limit.speed, life, share));
    let dampen = 1.0 - (1.0 - limit.dampen).powf(step * FRAMES_PER_SECOND);
    toward * if most < speed { (most - speed) * dampen + speed } else { speed }
}

#[cfg(test)]
pub(crate) mod tests;
