use fastrand::Rng;
use glam::{Affine3A, Quat, Vec3};
use sf_maps::draw::{Amount, Gradient, Offspring, ParticleSystem, PerAxis, Shape, ShapeKind, Tint};
use sf_maps::evaluate;

const LONGEST_STEP: f32 = 0.05;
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
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub moving: Vec3,
    pub age: f32,
    pub lifetime: f32,
    start_size: Vec3,
    start_color: [f32; 4],
    pub rotation: Vec3,
    noise_offset: Vec3,
    shares: Shares,
    way: f32,
    before: Reached,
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
    random: Rng,
    time: f32,
    waits: f32,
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

fn per_axis(value: &PerAxis, time: f32, share: f32) -> Vec3 {
    let [x, y, z] = &value.axes;
    if value.separate {
        Vec3::new(amount(x, time, share), amount(y, time, share), amount(z, time, share))
    } else {
        Vec3::splat(amount(x, time, share))
    }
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
            random: Rng::with_seed(seed),
            time: 0.0,
            waits: 0.0,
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
            self.waits = 0.0;
            let mut left = self.system.seconds;
            while left > 0.0 {
                self.step(left.min(1.0 / FRAMES_PER_SECOND) / self.system.speed.max(f32::EPSILON));
                left -= 1.0 / FRAMES_PER_SECOND;
            }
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
        (self.time, self.owed, self.playing) = (0.0, 0.0, true);
        self.waits = amount(&self.system.delay, 0.0, self.random.f32());
    }

    pub fn keep_playing(&mut self) {
        if self.is_on && !self.playing {
            self.play();
        }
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

    pub fn step(&mut self, seconds: f32) {
        if !self.is_on {
            return;
        }
        for particle in &mut self.particles {
            particle.before = Reached { age: particle.age, way: particle.way };
        }
        let mut left = seconds * self.system.speed;
        while left > 0.0 {
            let step = left.min(LONGEST_STEP);
            self.advance(step);
            self.waits -= step;
            if self.waits <= 0.0 {
                self.emit(step);
            }
            left -= step;
        }
        self.emit_along_the_way();
    }

    pub fn size(&self, particle: &Particle) -> Vec3 {
        let life = particle.age / particle.lifetime;
        let over_life = self.system.size_over_life.as_ref();
        particle.start_size * over_life.map_or(Vec3::ONE, |size| per_axis(size, life, particle.shares.size))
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
        let time = (self.time / self.system.seconds).fract();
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

    fn emit(&mut self, step: f32) {
        if !self.playing {
            return;
        }
        let (before, length) = (self.time, self.system.seconds);
        self.time += step;
        if !self.system.emits {
            self.playing = self.system.loops || self.time < length;
            return;
        }
        self.owed += amount(&self.system.per_second, (before / length).fract(), self.random.f32()) * step;
        for burst in self.system.bursts.clone() {
            let due = |time: f32| before % length <= time && time < before % length + step;
            let times = (0..burst.cycles.max(1)).filter(|cycle| due(burst.at + *cycle as f32 * burst.every)).count();
            for _ in 0..times {
                self.owed += self.random.i32(burst.least..=burst.most.max(burst.least)) as f32;
            }
        }
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            if self.particles.len() < self.system.most as usize {
                let particle = self.born();
                self.particles.push(particle);
            }
        }
        self.playing = self.system.loops || self.time < length;
    }

    fn born(&mut self) -> Particle {
        let time = (self.time / self.system.seconds).fract();
        let turn = self.turn();
        let random = &mut self.random;
        let (place, direction) = birth(self.system.shape.as_ref(), random);
        let place = place * self.shape_scale;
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
            age: 0.0,
            lifetime: amount(&self.system.start_lifetime, time, random.f32()).max(f32::EPSILON),
            start_size: per_axis(&self.system.start_size, time, random.f32()),
            start_color: tint(&self.system.start_color, time, random.f32()),
            rotation: per_axis(&self.system.start_rotation, time, random.f32()),
            noise_offset: Vec3::new(random.f32(), random.f32(), random.f32()) * 100.0,
            shares: Shares {
                size: random.f32(),
                rotation: random.f32(),
                color: random.f32(),
                velocity: random.f32(),
                force: random.f32(),
                limit: random.f32(),
            },
            way: 0.0,
            before: Reached::default(),
        }
    }

    fn advance(&mut self, step: f32) {
        let system = &self.system;
        let gravity = Vec3::Y * self.gravity * amount(&system.gravity, (self.time / system.seconds).fract(), 0.5);
        let gravity = if system.in_world { gravity } else { self.world.matrix3.inverse() * gravity };
        self.particles.retain_mut(|particle| {
            particle.age += step;
            let life = particle.age / particle.lifetime;
            if life >= 1.0 {
                return false;
            }
            let shares = particle.shares;
            particle.velocity += gravity * step;
            if let Some((force, _)) = &system.force {
                particle.velocity += per_axis(force, life, shares.force) * step;
            }
            let drift = system.velocity.as_ref().map(|(velocity, _)| per_axis(velocity, life, shares.velocity));
            if let Some(limit) = &system.limit {
                let most = amount(&limit.speed, life, shares.limit);
                let speed = particle.velocity.length();
                if speed > most && speed > 0.0 {
                    let kept = 1.0 - (1.0 - limit.dampen).powf(step * FRAMES_PER_SECOND);
                    particle.velocity *= mix(speed, most, kept) / speed;
                }
            }
            let noise = system.noise.as_ref().map(|noise| {
                let scroll = Vec3::Z * amount(&noise.scroll, life, 0.5) * particle.age;
                let at = particle.position * noise.frequency + particle.noise_offset + scroll;
                crate::noise::curl(at) * per_axis(&noise.strength, life, 0.5)
            });
            particle.moving = particle.velocity + drift.unwrap_or_default() + noise.unwrap_or_default();
            particle.position += particle.moving * step;
            particle.way += particle.moving.length() * step;
            if let Some(turning) = &system.rotation_over_life {
                particle.rotation += per_axis(turning, life, shares.rotation) * step;
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3};
    use sf_maps::draw::{Amount, ParticleSystem, PerAxis, Tint};

    use super::Emitter;

    const GRAVITY: f32 = -20.0;

    fn rain() -> ParticleSystem {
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
            collides: false,
            others: vec![],
        }
    }

    fn run(seed: u64, seconds: f32) -> Emitter {
        let mut emitter = Emitter::new(rain(), Affine3A::IDENTITY, Vec3::ONE, GRAVITY, seed);
        for _ in 0..(seconds * 60.0) as usize {
            emitter.step(1.0 / 60.0);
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
            emitter.step(0.02);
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
            emitter.step(1.0);
        }
        emitter.keep_playing();
        assert!(emitter.particles.is_empty());
        emitter.switch(true);
        assert_eq!(emitter.particles.len(), living);
        assert!(emitter.particles.iter().all(|particle| (particle.position.z - 50.0).abs() < 1e-3));
    }

    #[test]
    fn the_same_seed_gives_the_same_particles() {
        let places = |seed| run(seed, 3.0).particles.iter().map(|particle| particle.position).collect::<Vec<_>>();
        assert_eq!(places(7), places(7));
    }
}
