use std::collections::VecDeque;

use glam::{Affine3A, EulerRot, Quat, Vec3};
use sf_maps::draw::{Amount, Gradient, Limit, ParticleSystem, PerAxis, Tint};
use sf_maps::{UnityRandom, evaluate};
use sf_physics::unity::reciprocal;

use births::{Start, directed, starts};
use collisions::{Ball, Met};
use emission::{Births, Emission, emits_along_the_way};
use offspring::{Brood, Conceived};
use random::{LANES, Lanes, Module, drawn, drawn_per_axis};
use strips::Left;

mod births;
mod collisions;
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
    start_color: [f32; 4],
    pub rotation: Vec3,
    spins_around: Vec3,
    seed: u32,
    owed_to_offspring: Vec<f32>,
    strip: VecDeque<Left>,
}

#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub gravity: f32,
    pub wind: Vec3,
}

#[derive(Clone, Debug)]
pub struct Emitter {
    system: ParticleSystem,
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
    emission: Emission,
    time: f32,
    waits: f32,
    waits_for_a_step: f32,
    came_from: Vec3,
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

fn along<T: Copy>(keys: &[(f32, T)], time: f32, steps: bool, blend: impl Fn(T, T, f32) -> T, none: T) -> T {
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return none };
    let next = keys.partition_point(|key| key.0 <= time);
    if next == 0 {
        return first.1;
    }
    if next == keys.len() {
        return last.1;
    }
    let (from, to) = (keys[next - 1], keys[next]);
    if steps { to.1 } else { blend(from.1, to.1, (time - from.0) / (to.0 - from.0)) }
}

fn gradient(value: &Gradient, time: f32) -> [f32; 4] {
    let blend = |low: [f32; 3], high: [f32; 3], share| std::array::from_fn(|part| mix(low[part], high[part], share));
    let [red, green, blue] = along(&value.colors, time, value.steps, blend, [1.0; 3]);
    [red, green, blue, along(&value.alphas, time, value.steps, mix, 1.0)]
}

fn tint(value: &Tint, time: f32, share: f32) -> [f32; 4] {
    let blend = |low: [f32; 4], high: [f32; 4]| std::array::from_fn(|part| mix(low[part], high[part], share));
    match value {
        Tint::Color(color) => *color,
        Tint::Gradient(colors) => gradient(colors, time),
        Tint::BetweenColors(low, high) => blend(*low, *high),
        Tint::BetweenGradients(low, high) => blend(gradient(low, time), gradient(high, time)),
        Tint::RandomColor(colors) => gradient(colors, share),
    }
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
        let mut emitter = Self {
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
            seed: 0,
            first_values: Lanes::new(0),
            places: Lanes::new(0),
            emission: Emission::new(0),
            time: 0.0,
            waits: 0.0,
            waits_for_a_step: 0.0,
            came_from: node.translation.into(),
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
        (self.first_values, self.places) = (Lanes::new(self.seed), Lanes::new(self.seed));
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
        self.update(lived / self.system.speed.max(SLOWEST), Some(FIXED_STEP), obstacles);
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
        let seed = self.seeds.next_state();
        self.play_from(seed);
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
        let before = std::mem::replace(&mut self.came_from, now);
        let before = if std::mem::take(&mut self.has_just_started) { now } else { before };
        if seconds > HARDLY_ANY {
            self.moves = if self.system.in_world { (now - before) / seconds } else { Vec3::ZERO };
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

    fn collide(&mut self, obstacles: &Obstacles) {
        const A_BIT_AWAY: f32 = 1e-6;
        let Some(collision) = self.system.collision.clone() else { return };
        let there = self.placed();
        let back = there.inverse();
        let mut particles = std::mem::take(&mut self.particles);
        for particle in &mut particles {
            let to = there.transform_point3(particle.position);
            let from = to - there.transform_vector3(particle.came_by);
            let radius = self.size(particle).max_element() * collision.radius_scale * 0.5;
            let ball = Ball { radius, layers: collision.layers, notices_what_it_is_in: collision.from_inside };
            let Some(Met { at, facing }) = obstacles.first_between(from, to, ball) else { continue };
            let life = particle.life();
            let share = |amount_of: &Amount| amount(amount_of, life, 0.5);
            let kept = 1.0 - share(&collision.dampen);
            let bounced = |way: Vec3| {
                let way = way * kept;
                way - facing * way.dot(facing) * (1.0 + share(&collision.bounce))
            };
            let at = at + facing * (radius + A_BIT_AWAY);
            let moving = bounced(there.transform_vector3(particle.moving));
            let carried = particle.moving - particle.velocity;
            particle.position = back.transform_point3(at + bounced(to - at));
            particle.velocity = back.transform_vector3(moving) - carried;
            particle.percent += share(&collision.energy_loss) * Particle::WHOLE_LIFE;
            if !(collision.slowest..=collision.fastest).contains(&moving.length()) {
                particle.percent = f32::INFINITY;
            }
        }
        bury(&mut particles, 0, 1);
        self.particles = particles;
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
        let Some(over_life) = &self.system.color_over_life else { return particle.start_color };
        let color = tint(over_life, particle.life(), drawn(particle.seed, Module::Color));
        std::array::from_fn(|part| particle.start_color[part] * color[part])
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
        const FAR_BEHIND: f32 = 10.0;
        const BEHIND: f32 = 5.0;
        const LARGE_STEP: f32 = 0.2;
        let length = self.system.seconds;
        let mut step = usual_step;
        while step <= self.waits_for_a_step {
            if self.waits_for_a_step <= BEHIND {
                step = usual_step;
            } else if self.waits_for_a_step > FAR_BEHIND && step <= 1.0 {
                step = length.min(1.0);
            } else if self.waits_for_a_step <= FAR_BEHIND && step <= LARGE_STEP {
                step = length.min(LARGE_STEP);
            }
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
        let own = &self.system;
        let random = &mut self.first_values;
        let seeds = random.seeds();
        let lifetimes = random.values();
        let sizes = shares_per_axis(random, own.start_size.separate, [1, 2]);
        let turned = shares_per_axis(random, own.start_rotation.separate, [0, 1]);
        let colors = random.values();
        let forward = directed(cradle.frame.z_axis.into()).unwrap_or(Vec3::ZERO);
        let starts = own.shape.as_ref().map(|shape| starts(shape, &mut self.places));
        std::array::from_fn(|lane| {
            let seed = seeds[lane];
            let (position, mut velocity, spins_around) = match &starts {
                None => (cradle.frame.translation.into(), forward, Vec3::Z),
                Some(starts) => {
                    let Start { place, toward } = starts[lane];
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
            let rotation = turns(&own.start_rotation, time, turned[lane]);
            Particle {
                position,
                velocity,
                moving: velocity,
                came_by: Vec3::ZERO,
                percent: 0.0,
                one_over_lifetime: reciprocal(amount(&own.start_lifetime, time, lifetimes[lane]).max(SHORTEST_LIFE)),
                start_size: per_axis(&own.start_size, time, sizes[lane]).max(Vec3::ZERO),
                start_color: tint(&own.start_color, time, colors[lane]),
                rotation: if is_flipped { -rotation } else { rotation },
                spins_around,
                seed,
                owed_to_offspring: Vec::new(),
                strip: VecDeque::new(),
            }
        })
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
                particle.position -= moves * ((share + births.steps_left) * births.seconds);
                self.move_a_particle(particle, share * births.seconds, pull, from == 0);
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
            self.move_a_particle(particle, step, pull, true);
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

    fn move_a_particle(&self, particle: &mut Particle, step: f32, pull: Pull, has_noise: bool) {
        let system = &self.system;
        let (life, seed) = (particle.life(), particle.seed);
        let through_life = |given: &Option<(PerAxis, bool)>, module: Module| {
            let (toward, is_in_the_world) = given.as_ref()?;
            Some(self.directed(per_axis(toward, life, drawn_per_axis(seed, module)), *is_in_the_world))
        };
        let mut carried = through_life(&system.velocity, Module::Velocity).unwrap_or_default();
        if has_noise {
            carried += self.noise_at(particle);
        }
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
