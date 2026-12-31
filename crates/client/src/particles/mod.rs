use fastrand::Rng;
use std::collections::VecDeque;

use glam::{Affine3A, EulerRot, Quat, Vec3};
use sf_maps::draw::{Amount, Gradient, Limit, Offspring, ParticleSystem, PerAxis, Shape, ShapeKind, Tint};
use sf_maps::evaluate;
use sf_physics::unity::reciprocal;

use collisions::{Ball, Met};
use strips::Left;

mod collisions;
mod noise;
mod strips;

pub use collisions::Obstacles;

const LONGEST_STEP: f32 = 0.03;
const FRAMES_PER_SECOND: f32 = 30.0;
const HIERARCHY: i32 = 0;
const LOCAL: i32 = 1;

/// A value between two curves keeps its share for the particle's whole life, so every module draws its own once.
#[derive(Clone, Copy, Debug)]
struct Shares {
    size: f32,
    rotation: f32,
    color: f32,
    velocity: f32,
    force: f32,
    limit: f32,
    noise: f32,
    collision: f32,
    strip: f32,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub moving: Vec3,
    came_by: Vec3,
    pub age: f32,
    pub lifetime: f32,
    start_size: Vec3,
    start_color: [f32; 4],
    pub rotation: Vec3,
    spins_around: Vec3,
    shares: Shares,
    way: f32,
    before: Reached,
    strip: VecDeque<Left>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Reached {
    age: f32,
    way: f32,
}

#[derive(Clone, Debug)]
pub struct Emitter {
    system: ParticleSystem,
    own_scale: Vec3,
    world: Affine3A,
    scale: Vec3,
    turn: Quat,
    shape_scale: Vec3,
    gravity: f32,
    field: Vec3,
    scrolled: f32,
    strips_time: f32,
    random: Rng,
    time: f32,
    waits: f32,
    waits_for_a_step: f32,
    owed: f32,
    owed_for_the_way: f32,
    came_from: Vec3,
    is_on: bool,
    playing: bool,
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

fn per_axis(value: &PerAxis, time: f32, share: f32) -> Vec3 {
    let [x, y, z] = &value.axes;
    if value.separate {
        Vec3::new(amount(x, time, share), amount(y, time, share), amount(z, time, share))
    } else {
        Vec3::splat(amount(x, time, share))
    }
}

fn turns(value: &PerAxis, time: f32, share: f32) -> Vec3 {
    let [_, _, only] = &value.axes;
    if value.separate { per_axis(value, time, share) } else { Vec3::Z * amount(only, time, share) }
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

fn on_sphere(random: &mut Rng) -> Vec3 {
    let height = mix(-1.0, 1.0, random.f32());
    let turn = random.f32() * std::f32::consts::TAU;
    let around = (1.0 - height * height).max(0.0).sqrt();
    Vec3::new(around * turn.cos(), around * turn.sin(), height)
}

fn birth(shape: Option<&Shape>, random: &mut Rng) -> (Vec3, Vec3) {
    let Some(shape) = shape else { return (Vec3::ZERO, Vec3::Z) };
    let inside = |random: &mut Rng, power: f32| if shape.only_surface { 1.0 } else { random.f32().powf(power) };
    let (place, direction) = match shape.kind {
        ShapeKind::Sphere | ShapeKind::HalfSphere => {
            let mut direction = on_sphere(random);
            if shape.kind == ShapeKind::HalfSphere {
                direction.z = direction.z.abs();
            }
            (direction * shape.radius * inside(random, 1.0 / 3.0), direction)
        }
        ShapeKind::Cone => {
            let turn = random.f32() * shape.arc.to_radians();
            let across = Vec3::new(turn.cos(), turn.sin(), 0.0) * inside(random, 0.5);
            let lean = shape.angle.to_radians();
            (across * shape.radius, (across * lean.sin() + Vec3::Z * lean.cos()).normalize())
        }
        ShapeKind::Box => {
            let place = Vec3::new(random.f32(), random.f32(), random.f32()) - 0.5;
            (place * Vec3::from(shape.sides), Vec3::Z)
        }
    };
    let direction = direction.lerp(on_sphere(random), shape.random_direction);
    (place, direction.lerp(place.normalize_or(direction), shape.outward_direction).normalize_or(Vec3::Z))
}

fn across(ways: [Vec3; 2]) -> Vec3 {
    const HARDLY_LONG: f32 = 0.01;
    let mut found = ways.into_iter().map(|way| Vec3::Z.cross(way));
    found.find(|axis| axis.length_squared() > HARDLY_LONG).map_or(Vec3::Y, Vec3::normalize)
}

impl Emitter {
    pub fn new(system: ParticleSystem, node: Affine3A, own_scale: Vec3, gravity: f32, seed: u64) -> Self {
        let mut emitter = Self {
            system,
            own_scale,
            world: Affine3A::IDENTITY,
            scale: Vec3::ONE,
            turn: Quat::IDENTITY,
            shape_scale: Vec3::ONE,
            gravity,
            field: noise::field_of(seed as u32),
            scrolled: 0.0,
            strips_time: 0.0,
            random: Rng::with_seed(seed),
            time: 0.0,
            waits: 0.0,
            waits_for_a_step: 0.0,
            owed: 0.0,
            owed_for_the_way: 0.0,
            came_from: node.translation.into(),
            is_on: true,
            playing: false,
            particles: Vec::new(),
        };
        emitter.follow(node);
        emitter.awake();
        emitter
    }

    fn awake(&mut self) {
        (self.came_from, self.owed_for_the_way) = (self.world.translation.into(), 0.0);
        if !self.system.plays_on_awake {
            return;
        }
        self.play();
        if self.system.prewarmed && self.system.loops {
            self.prewarm();
        }
    }

    /// Whoever starts prewarmed has lived as long as its oldest particle. The engine takes that time in large steps at
    /// first, and a step as long as the whole system emits nothing.
    fn prewarm(&mut self) {
        const FIXED_STEP: f32 = 0.01666;
        let lived = largest(&self.system.start_lifetime);
        let length = self.system.seconds;
        (self.time, self.waits, self.waits_for_a_step) = ((length - lived % length) % length, 0.0, lived);
        self.go_on(FIXED_STEP, Vec3::ZERO);
        (self.time, self.owed, self.waits_for_a_step) = (0.0, 0.0, 0.0);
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

    pub fn leave_births_to_another(&mut self) {
        self.system.plays_on_awake = false;
        self.stop();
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

    pub fn play(&mut self) {
        (self.time, self.owed, self.waits_for_a_step, self.playing) = (0.0, 0.0, 0.0, true);
        self.waits = amount(&self.system.delay, 0.0, self.random.f32());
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
        self.playing = false;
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

    pub fn let_emit(&mut self, emits: bool) {
        self.system.emits = emits;
    }

    pub fn spray(&mut self, particles: u32) {
        for _ in 0..particles {
            let particle = self.born();
            self.particles.push(particle);
        }
    }

    pub fn step(&mut self, seconds: f32, wind: Vec3) {
        if !self.is_on {
            return;
        }
        for particle in &mut self.particles {
            particle.before = Reached { age: particle.age, way: particle.way };
        }
        let seconds = seconds * self.system.speed;
        self.waits_for_a_step += seconds;
        if seconds > 0.0 {
            self.go_on(seconds / (seconds / LONGEST_STEP).ceil(), wind);
        }
        self.emit_along_the_way();
    }

    pub fn collide(&mut self, obstacles: &Obstacles) {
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
            let life = particle.age / particle.lifetime;
            let share = |amount_of: &Amount| amount(amount_of, life, particle.shares.collision);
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
            particle.age += share(&collision.energy_loss) * particle.lifetime;
            if !(collision.slowest..=collision.fastest).contains(&moving.length()) {
                particle.age = particle.lifetime;
            }
        }
        particles.retain(|particle| particle.age < particle.lifetime);
        self.particles = particles;
    }

    pub fn size(&self, particle: &Particle) -> Vec3 {
        let life = particle.age / particle.lifetime;
        let over_life = self.system.size_over_life.as_ref();
        particle.start_size * over_life.map_or(Vec3::ONE, |size| per_axis(size, life, particle.shares.size))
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
        let life = particle.age / particle.lifetime;
        let over_life = self.system.color_over_life.as_ref();
        let color = over_life.map_or([1.0; 4], |color| tint(color, life, particle.shares.color));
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

    pub fn give_birth(&self, child: &mut Self, how: &Offspring) {
        if !child.is_on || !child.system.emits {
            return;
        }
        for parent in &self.particles {
            let share = parent.age / child.system.seconds;
            if share > 1.0 && !child.system.loops {
                continue;
            }
            let due = |rate: &Amount, from: f32, to: f32| {
                let rate = amount(rate, share.fract(), 0.5);
                ((rate * to).floor() - (rate * from).floor()).max(0.0) as u32
            };
            let by_age = due(&child.system.per_second, parent.before.age, parent.age);
            let births = by_age + due(&child.system.per_distance, parent.before.way, parent.way);
            let from = self.placed();
            for _ in 0..births {
                let mut born = child.born();
                let own = child.placed().inverse();
                born.position += own.transform_point3(from.transform_point3(parent.position))
                    - own.transform_point3(child.world.translation.into());
                if let Some((_, inherited)) = &child.system.inherited_velocity {
                    let velocity = own.transform_vector3(from.transform_vector3(parent.moving));
                    born.velocity += velocity * amount(inherited, share.fract(), 0.5);
                }
                if how.inherits_size {
                    born.start_size *= self.size(parent);
                }
                if how.inherits_color {
                    let color = self.color(parent);
                    born.start_color = std::array::from_fn(|part| born.start_color[part] * color[part]);
                }
                if child.particles.len() < child.system.most as usize {
                    child.particles.push(born);
                }
            }
        }
    }

    fn emit_along_the_way(&mut self) {
        let now = Vec3::from(self.world.translation);
        let way = now - std::mem::replace(&mut self.came_from, now);
        if !self.playing || !self.system.emits || !self.system.in_world || self.waits > 0.0 {
            return;
        }
        let time = self.time / self.system.seconds;
        self.owed_for_the_way += amount(&self.system.per_distance, time, 0.5) * way.length();
        let births = self.owed_for_the_way.floor();
        self.owed_for_the_way -= births;
        for birth in 0..births as usize {
            if self.particles.len() < self.system.most as usize {
                let mut particle = self.born();
                particle.position -= way * (birth as f32 / births);
                self.particles.push(particle);
            }
        }
    }

    fn go_on(&mut self, usual_step: f32, wind: Vec3) {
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
            self.advance(step, wind);
            self.leave_strips(step);
            let mut emits_for = step;
            if before == 0.0 && self.waits > 0.0 {
                let left = self.waits - step;
                (emits_for, self.waits) = ((-left).max(0.0), left.max(0.0));
            }
            if self.playing && self.system.emits && emits_for > 0.0 {
                self.emit([before, self.time], emits_for);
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

    fn rate(&mut self, time: f32, seconds: f32) -> f32 {
        let share = self.random.f32();
        amount(&self.system.per_second, time / self.system.seconds, share).max(0.0) * seconds
    }

    fn bursts(&mut self, [from, to]: [f32; 2], goes_straight: bool) -> usize {
        let mut found = 0;
        for burst in &self.system.bursts {
            let cycle = |time: f32| ((time - burst.at) / burst.every) as i32;
            let is_first = from <= burst.at && burst.at < to;
            let has_more = burst.cycles == 0 || from - burst.at < burst.every * (burst.cycles - 1) as f32;
            let comes_again = goes_straight && burst.cycles != 1 && burst.at < from && has_more;
            if is_first || (comes_again && cycle(from) < cycle(to)) {
                found += self.random.i32(burst.least..=burst.most.max(burst.least));
            }
        }
        found.max(0) as usize
    }

    /// What a rate gives is spread over the step, and what a burst gives comes at its end.
    fn emit(&mut self, [from, to]: [f32; 2], seconds: f32) {
        const A_BIT_BEYOND: f32 = 0.0001;
        const NOTHING: f32 = 0.0001;
        let length = self.system.seconds;
        let goes_straight = from <= to;
        let mut due = 0.0;
        let mut at_once = 0;
        let mut end = to;
        if !goes_straight {
            due += self.rate(to, to);
            at_once += self.bursts([0.0, to], true);
            end = length;
        }
        due += self.rate(from, end - from);
        at_once += self.bursts([from, if goes_straight { to } else { length + A_BIT_BEYOND }], goes_straight);
        self.owed += due;
        let spread = self.owed.floor();
        self.owed -= spread;
        let apart = if due < NOTHING { 1.0 } else { 1.0 / due };
        for birth in 0..spread as usize + at_once {
            let share =
                if birth < spread as usize { ((birth as f32 + self.owed) * apart).clamp(0.0, 1.0) } else { 0.0 };
            if self.particles.len() >= self.system.most as usize {
                return;
            }
            let mut particle = self.born();
            self.move_a_particle(&mut particle, share * seconds, Vec3::ZERO);
            particle.came_by = Vec3::ZERO;
            if particle.age < particle.lifetime {
                self.particles.push(particle);
            }
        }
    }

    fn born(&mut self) -> Particle {
        let time = self.time / self.system.seconds;
        let turn = self.turn();
        let random = &mut self.random;
        let (place, direction) = birth(self.system.shape.as_ref(), random);
        let place = place * self.shape_scale;
        let spins_around = self.system.shape.as_ref().map_or(Vec3::Z, |_| across([direction, place]));
        let mut velocity = direction * amount(&self.system.start_speed, time, random.f32());
        let mut position = place;
        if self.system.in_world {
            position = self.world.transform_point3(place);
            velocity = turn * velocity;
        }
        Particle {
            position,
            velocity,
            moving: velocity,
            came_by: Vec3::ZERO,
            age: 0.0,
            lifetime: amount(&self.system.start_lifetime, time, random.f32()).max(f32::EPSILON),
            start_size: per_axis(&self.system.start_size, time, random.f32()),
            start_color: tint(&self.system.start_color, time, random.f32()),
            rotation: turns(&self.system.start_rotation, time, random.f32()),
            spins_around,
            shares: Shares {
                size: random.f32(),
                rotation: random.f32(),
                color: random.f32(),
                velocity: random.f32(),
                force: random.f32(),
                limit: random.f32(),
                noise: random.f32(),
                collision: random.f32(),
                strip: random.f32(),
            },
            way: 0.0,
            before: Reached::default(),
            strip: VecDeque::new(),
        }
    }

    /// The engine keeps some directions in the world and some in the object, and particles live in either of them.
    fn directed(&self, toward: Vec3, is_in_the_world: bool) -> Vec3 {
        match (self.system.in_world, is_in_the_world) {
            (true, false) => self.world.matrix3 * toward,
            (false, true) => self.world.matrix3.inverse() * toward,
            _ => toward,
        }
    }

    fn advance(&mut self, step: f32, wind: Vec3) {
        let time = self.time / self.system.seconds;
        let falls = Vec3::Y * self.gravity * step * amount(&self.system.gravity, time, 0.5);
        let blown = wind * self.system.external_forces.unwrap_or_default() * step;
        let always = self.directed(falls + blown, true);
        self.scrolled += self.system.noise.as_ref().map_or(0.0, |noise| amount(&noise.scroll, time, 1.0) * step);
        let mut particles = std::mem::take(&mut self.particles);
        particles.retain_mut(|particle| {
            self.move_a_particle(particle, step, always);
            particle.age < particle.lifetime
        });
        self.particles = particles;
    }

    fn move_a_particle(&self, particle: &mut Particle, step: f32, always: Vec3) {
        let (system, shares) = (&self.system, particle.shares);
        let life = particle.age / particle.lifetime;
        let through_life = |given: &Option<(PerAxis, bool)>, share: f32| {
            let (toward, is_in_the_world) = given.as_ref()?;
            Some(self.directed(per_axis(toward, life, share), *is_in_the_world))
        };
        let mut carried = through_life(&system.velocity, shares.velocity).unwrap_or_default();
        if let Some(noise) = &system.noise {
            let damping = if noise.damping { reciprocal(noise.frequency) } else { 1.0 };
            let strength = per_axis(&noise.strength, life, shares.noise) * damping;
            carried += noise::flow(noise, self.field, particle.position, self.scrolled) * strength;
        }
        particle.velocity += always + through_life(&system.force, shares.force).unwrap_or_default() * step;
        if let Some(limit) = &system.limit {
            particle.velocity = held_back(particle.velocity + carried, limit, life, shares.limit, step) - carried;
        }
        particle.moving = particle.velocity + carried;
        particle.came_by = particle.moving * step;
        particle.position += particle.came_by;
        particle.way += particle.moving.length() * step;
        particle.age += step;
        if let Some(turning) = &system.rotation_over_life {
            particle.rotation += turns(turning, life, shares.rotation) * step;
        }
    }
}

fn held_back(moving: Vec3, limit: &Limit, life: f32, share: f32, step: f32) -> Vec3 {
    const STANDS_BELOW: f32 = 1e-5;
    let (square, most) = (moving.length_squared(), amount(&limit.speed, life, share));
    if square <= STANDS_BELOW {
        return Vec3::ZERO;
    }
    let (speed, dampen) = (square.sqrt(), 1.0 - (1.0 - limit.dampen).powf(step * FRAMES_PER_SECOND));
    moving / speed * if speed > most { mix(speed, most, dampen) } else { speed }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use glam::{Affine3A, Quat, Vec3};
    use sf_maps::draw::{Amount, Burst, ParticleSystem, PerAxis, Tint};
    use sf_maps::{Curve, Key};

    use super::{Emitter, across};

    const GRAVITY: f32 = -20.0;

    pub(super) fn rain() -> ParticleSystem {
        let same = |value| PerAxis { axes: [0; 3].map(|_| Amount::Constant(value)), separate: false };
        ParticleSystem {
            seconds: 1.0,
            speed: 1.0,
            loops: true,
            prewarmed: false,
            plays_on_awake: true,
            delay: Amount::Constant(0.0),
            in_world: true,
            scaling: 1,
            start_lifetime: Amount::Constant(2.0),
            start_speed: Amount::Constant(0.0),
            start_color: Tint::Color([1.0; 4]),
            start_size: same(1.0),
            start_rotation: same(0.0),
            flipped_rotation: 0.0,
            most: 1000,
            gravity: Amount::Constant(1.0),
            shape: None,
            emits: true,
            per_second: Amount::Constant(50.0),
            per_distance: Amount::Constant(0.0),
            bursts: Vec::new(),
            size_over_life: None,
            rotation_over_life: None,
            color_over_life: None,
            velocity: None,
            inherited_velocity: None,
            force: None,
            external_forces: None,
            limit: None,
            noise: None,
            collision: None,
            others: vec![],
            strips: None,
        }
    }

    fn run(seed: u64, seconds: f32) -> Emitter {
        let mut emitter = Emitter::new(rain(), Affine3A::IDENTITY, Vec3::ONE, GRAVITY, seed);
        for _ in 0..(seconds * 60.0) as usize {
            emitter.step(1.0 / 60.0, Vec3::ZERO);
        }
        emitter
    }

    #[test]
    fn as_many_live_as_are_born_in_a_lifetime() {
        assert!(run(1, 5.0).particles.len().abs_diff(100) <= 2);
    }

    #[test]
    fn they_fall_as_far_as_gravity_takes_them() {
        let emitter = run(1, 5.0);
        let oldest = emitter.particles.iter().max_by(|a, b| a.age.total_cmp(&b.age)).expect("a particle");
        let fallen = 0.5 * -GRAVITY * oldest.age * oldest.age;
        assert!((-oldest.position.y / fallen - 1.0).abs() < 0.02, "{} for {fallen}", oldest.position.y);
    }

    #[test]
    fn a_moving_one_leaves_as_many_behind_as_its_way_is_long() {
        let system = ParticleSystem {
            per_second: Amount::Constant(0.0),
            per_distance: Amount::Constant(3.0),
            delay: Amount::Constant(0.1),
            gravity: Amount::Constant(0.0),
            ..rain()
        };
        let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, GRAVITY, 1);
        for step in 1..=20_u8 {
            emitter.follow(Affine3A::from_translation(Vec3::Z * f32::from(step)));
            emitter.step(0.02, Vec3::ZERO);
        }
        assert_eq!(emitter.particles.len(), 16 * 3, "none before the delay is over");
        let mut places: Vec<f32> = emitter.particles.iter().map(|particle| particle.position.z).collect();
        places.sort_by(f32::total_cmp);
        assert!(places.windows(2).all(|pair| (pair[1] - pair[0] - 1.0 / 3.0).abs() < 1e-3), "{places:?}");
    }

    #[test]
    fn a_switched_off_one_loses_its_particles_and_starts_again_where_it_is_switched_on() {
        let system = ParticleSystem { prewarmed: true, seconds: 3.0, per_distance: Amount::Constant(3.0), ..rain() };
        let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, GRAVITY, 1);
        let living = emitter.particles.len();
        assert!(living > 90, "{living} of a full rain");
        emitter.switch(false);
        for scale in [0.0, 1.0] {
            let away = Affine3A::from_translation(Vec3::Z * 50.0) * Affine3A::from_scale(Vec3::splat(scale));
            emitter.follow(away);
            emitter.step(1.0, Vec3::ZERO);
        }
        emitter.keep_playing();
        assert!(emitter.particles.is_empty());
        emitter.switch(true);
        assert_eq!(emitter.particles.len(), living);
        assert!(emitter.particles.iter().all(|particle| (particle.position.z - 50.0).abs() < 1e-3));
    }

    #[test]
    fn a_prewarmed_one_ends_its_first_life_at_the_start_of_a_turn() {
        let key = |time, value| Key { time, value, slope_in: 0.0, slope_out: f32::INFINITY };
        let late = Curve { keys: vec![key(0.0, 0.0), key(0.5, 1.0), key(1.0, 1.0)] };
        let per_second = Amount::Curve { scale: 50.0, curve: late };
        let system = ParticleSystem { prewarmed: true, seconds: 4.0, per_second, ..rain() };
        let emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, GRAVITY, 1);
        assert!(emitter.particles.len().abs_diff(100) <= 3, "{}", emitter.particles.len());
    }

    #[test]
    fn one_angle_is_the_last_of_three_and_turns_around_an_axis_across_the_way() {
        let [none, quarter] = [0.0, FRAC_PI_2].map(Amount::Constant);
        let turned = |separate: bool| {
            let start_rotation = PerAxis { axes: [none.clone(), none.clone(), quarter.clone()], separate };
            let system = ParticleSystem { start_rotation, prewarmed: true, ..rain() };
            let emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, GRAVITY, 1);
            emitter.turned(&emitter.particles[0])
        };
        assert!(turned(false).abs_diff_eq(Quat::from_rotation_z(FRAC_PI_2), 1e-6));
        assert!(turned(true).abs_diff_eq(Quat::from_rotation_z(FRAC_PI_2), 1e-6));
        assert_eq!(across([Vec3::Y, Vec3::X]), Vec3::NEG_X);
        assert_eq!(across([Vec3::Z, Vec3::X * 3.0]), Vec3::Y);
        assert_eq!(across([Vec3::Z, Vec3::Z]), Vec3::Y);
    }

    #[test]
    fn who_plays_again_starts_over_and_keeps_its_particles() {
        let burst = Burst { at: 0.0, least: 1, most: 1, cycles: 1, every: 0.01 };
        let system = ParticleSystem {
            per_second: Amount::Constant(0.0),
            bursts: vec![burst],
            loops: false,
            plays_on_awake: false,
            ..rain()
        };
        let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, GRAVITY, 1);
        for flames in 1..=3 {
            emitter.play();
            emitter.step(0.05, Vec3::ZERO);
            assert_eq!(emitter.particles.len(), flames);
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_particles() {
        let places = |seed| run(seed, 3.0).particles.iter().map(|particle| particle.position).collect::<Vec<_>>();
        assert_eq!(places(7), places(7));
    }
}
