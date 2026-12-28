use glam::{Quat, Vec2, Vec3};
use sf_maps::{
    Animated, AreaSpawner, Call, CallAction, CodeAnimation, ConstantForce, DelayedSpawn, Direction, EffectId,
    Explosion, Part, PathMover, Snake, evaluate,
};

use crate::outline::flat;
use crate::scene::{NodeId, Scene};

const FADED_OUT_SHIFT: f32 = 2.0;
const PILLAR_TOP: f32 = 5.5;
const SCREEN_EDGE: f32 = 19.0;
const SCREEN_BOTTOM: f32 = -11.5;

pub struct Attached {
    pub node: NodeId,
    pub kind: Behaviour,
}

pub enum Behaviour {
    Animation(Animation),
    Spin { degrees_per_second: Vec3, delay: f32, turned: f32, ramp: f32, curve: sf_maps::Curve },
    Ghost(Ghost),
    Path(Path),
    Pillar(Pillar),
    ConstantForce { force: Vec3, relative: Vec3 },
    SteadyForce { direction: Direction, amount: f32 },
    SteadyMove { speed: f32 },
    Treadmill,
    Timer { left: f32, seconds: f32, repeat: bool, until: f32, on: bool, calls: Vec<Call>, first: NodeId },
    Touch { calls: Vec<Call>, ignore: f32, accepts: sf_maps::Accepts, done: bool, first: NodeId },
    Spawner { spawnable: u16, delay: f32, rate: f32, random: f32, counter: f32, left: i32, sync: bool },
    Area { spawner: AreaSpawner, age: f32, counter: f32 },
    Fuse { left: f32, burning: bool, removes_self: bool, makes: Option<EffectId> },
    Charge { explosion: Explosion, repeats_for: f32, due: bool },
    Beam { left: f32, from: NodeId, to: NodeId, explosion: Option<Explosion> },
    Expiry { left: f32 },
    OffScreen { age: f32 },
    Snake(SnakeMind),
    BlackHole,
}

pub struct Animation {
    pub motion: CodeAnimation,
    pub duration: f32,
    pub first: NodeId,
    base: Vec3,
    delay: f32,
    time: Option<f32>,
    loops_left: i32,
    fell: bool,
}

pub struct Ghost {
    pub on: bool,
    pub key: [f32; 2],
    on_seconds: f32,
    off_seconds: f32,
    start_after: f32,
    counter: f32,
    fade: Option<f32>,
    base: Vec3,
}

pub struct Path {
    pub mover: PathMover,
    pub key: [f32; 2],
    pub target: usize,
    pub stops: Vec<Vec2>,
    wait: f32,
    since_turn: f32,
    in_range: f32,
}

pub struct Pillar {
    pub value: f32,
    pub key: [f32; 2],
    cap: f32,
    multiplier: f32,
    start: f32,
    velocity: f32,
    since_stood_on: f32,
}

pub struct SnakeMind {
    pub snake: Snake,
    pub first: NodeId,
    pub object: Option<u16>,
    pub target: Option<u8>,
    pub age: f32,
    pub chased: f32,
    pub told_at: f32,
    pub offset: f32,
    pub pace: f32,
}

pub enum Outcome {
    Nothing,
    Calls(NodeId, Vec<Call>),
    Spawn { spawnable: u16, at: Vec3, rotation: Quat, sync: bool },
    Make { effect: EffectId, removes: bool },
    Explode(Explosion),
    Beam { from: Vec2, to: Vec2, explosion: Explosion },
    Remove,
}

pub struct Tick<'a> {
    pub seconds: f32,
    pub fighting: bool,
    pub random: &'a mut fastrand::Rng,
}

impl Tick<'_> {
    fn up_to(&mut self, most: f32) -> f32 {
        self.random.f32() * most
    }

    fn around(&mut self, spread: f32) -> f32 {
        (self.random.f32() * 2.0 - 1.0) * spread
    }
}

impl Behaviour {
    pub fn new(
        part: &Part,
        node: NodeId,
        first: NodeId,
        key: [f32; 2],
        scene: &Scene,
        luck: f32,
        random: &mut fastrand::Rng,
    ) -> Option<Self> {
        let base = scene.nodes[node].local.position;
        Some(match part {
            Part::CodeAnimation(motion) => {
                let local = &scene.nodes[node].local;
                let base = if motion.animates == Animated::Position { base } else { local.scale };
                let duration = motion.duration * luck + random.f32() * motion.random_duration;
                Self::Animation(Animation::new(motion, duration, first, base))
            }
            Part::Spin { degrees_per_second, start_seconds, delay, curve } => Self::Spin {
                degrees_per_second: (*degrees_per_second).into(),
                delay: *delay,
                turned: if *start_seconds == 0.0 { 1.0 } else { 0.0 },
                ramp: *start_seconds,
                curve: curve.clone(),
            },
            Part::GhostPlatform { on_seconds, off_seconds, start_after, start_on, .. } => Self::Ghost(Ghost {
                on: *start_on,
                key,
                on_seconds: *on_seconds,
                off_seconds: *off_seconds,
                start_after: *start_after,
                counter: 0.0,
                fade: None,
                base,
            }),
            Part::PathMover(mover) => Self::Path(Path::new(mover, node, first, key, scene)),
            Part::Pillar { value, value_cap, multiplier, .. } => Self::Pillar(Pillar {
                value: *value,
                key,
                cap: *value_cap,
                multiplier: *multiplier,
                start: base.y,
                velocity: 0.0,
                since_stood_on: 1.0,
            }),
            Part::ConstantForce(ConstantForce { force, relative_force, .. }) => {
                Self::ConstantForce { force: (*force).into(), relative: (*relative_force).into() }
            }
            Part::SteadyForce { direction, amount } => Self::SteadyForce { direction: *direction, amount: *amount },
            Part::SteadyMove { speed } => Self::SteadyMove { speed: *speed },
            Part::Treadmill => Self::Treadmill,
            Part::TimeEvent { seconds, calls, repeat, disable_after, enabled, .. } => Self::Timer {
                left: *seconds,
                seconds: *seconds,
                repeat: *repeat,
                until: *disable_after,
                on: *enabled,
                calls: calls.clone(),
                first,
            },
            Part::CollisionEvent { calls, ignore_seconds, accepts } => {
                Self::Touch { calls: calls.clone(), ignore: *ignore_seconds, accepts: *accepts, done: false, first }
            }
            Part::ObjectSpawner { spawnable, start_delay, rate, random: spread, limit, sync_position } => {
                Self::Spawner {
                    spawnable: *spawnable,
                    delay: *start_delay,
                    rate: *rate,
                    random: *spread,
                    counter: -random.f32() * spread,
                    left: *limit,
                    sync: *sync_position,
                }
            }
            Part::AreaSpawner(spawner) => Self::Area { spawner: spawner.clone(), age: 0.0, counter: 0.0 },
            Part::DelayedSpawn(DelayedSpawn { seconds, removes_self, waits_for_start, makes, .. }) => Self::Fuse {
                left: seconds * luck,
                burning: !waits_for_start,
                removes_self: *removes_self,
                makes: *makes,
            },
            Part::Explosion(explosion) => {
                Self::Charge { explosion: *explosion, repeats_for: explosion.repeats_for, due: explosion.at_start }
            }
            Part::Beam { seconds, from, to, explosion, .. } => {
                let [from, to] = [from, to].map(|end| first + *end as usize);
                Self::Beam { left: *seconds, from, to, explosion: scene.explosion_of(first + *explosion as usize) }
            }
            Part::RemoveAfter { seconds } => Self::Expiry { left: *seconds },
            Part::RemovedOffScreen => Self::OffScreen { age: 0.0 },
            Part::Snake(snake) => Self::Snake(SnakeMind::new(snake, first, random)),
            Part::BlackHole => Self::BlackHole,
            _ => return None,
        })
    }

    pub fn tick(&mut self, node: NodeId, scene: &mut Scene, tick: &mut Tick) -> Outcome {
        let seconds = tick.seconds;
        match self {
            Self::Animation(animation) => return animation.tick(node, scene, seconds),
            Self::Spin { degrees_per_second, delay, turned, ramp, curve } => {
                if *delay > 0.0 {
                    *delay -= seconds;
                    return Outcome::Nothing;
                }
                let mut share = 1.0;
                if *ramp != 0.0 {
                    *turned = (*turned + seconds / *ramp).min(1.0);
                    share = evaluate(curve, *turned);
                }
                let [x, y, z] = (*degrees_per_second * seconds * share).to_array().map(f32::to_radians);
                let turn = Quat::from_euler(glam::EulerRot::YXZ, y, x, z);
                let local = &mut scene.nodes[node].local;
                local.rotation = (local.rotation * turn).normalize();
                scene.carry(node);
            }
            Self::Ghost(ghost) => ghost.tick(node, scene, seconds),
            Self::Path(path) => path.tick(node, scene, seconds),
            Self::Pillar(pillar) => pillar.tick(node, scene, seconds),
            Self::ConstantForce { .. } | Self::SteadyForce { .. } | Self::SteadyMove { .. } | Self::Treadmill => {
                self.apply_force(node, scene, seconds);
            }
            Self::Timer { left, seconds: again, repeat, until, on, calls, first } if *on => {
                *left -= seconds;
                *until -= seconds;
                if *left < 0.0 && *until >= 0.0 {
                    (*on, *left) = (*repeat, *again);
                    return Outcome::Calls(*first, calls.clone());
                }
            }
            Self::Touch { ignore, .. } => *ignore -= seconds,
            Self::Spawner { spawnable, delay, rate, random, counter, left, sync } if tick.fighting => {
                *delay -= seconds;
                if *delay > 0.0 {
                    return Outcome::Nothing;
                }
                *counter += seconds;
                if *counter > *rate && *left > 0 {
                    (*left, *counter) = (*left - 1, -tick.up_to(*random));
                    let place = scene.place(node);
                    let (spawnable, sync) = (*spawnable, *sync);
                    return Outcome::Spawn { spawnable, at: place.position, rotation: place.rotation, sync };
                }
            }
            Self::Area { spawner, age, counter } if tick.fighting || spawner.always => {
                const WARM_UP: f32 = 1.5;
                *age += seconds;
                *counter += if *age < WARM_UP { 0.0 } else { seconds };
                if *counter > spawner.cooldown {
                    *counter = -tick.up_to(spawner.random_cooldown);
                    let center = if spawner.at_node { scene.place(node).position } else { spawner.center.into() };
                    let at = center + Vec3::from(spawner.spread.map(|spread| tick.around(spread)));
                    let rotation = Quat::from_rotation_x(tick.around(std::f32::consts::TAU));
                    return Outcome::Spawn { spawnable: spawner.spawnable, at, rotation, sync: spawner.sync_position };
                }
            }
            Self::Fuse { left, burning, removes_self, makes } if *burning => {
                *left -= seconds;
                if *left < 0.0 {
                    *burning = false;
                    return match makes {
                        Some(effect) => Outcome::Make { effect: *effect, removes: *removes_self },
                        None if *removes_self => Outcome::Remove,
                        None => Outcome::Nothing,
                    };
                }
            }
            Self::Charge { explosion, repeats_for, due } => {
                *repeats_for -= seconds;
                if std::mem::take(due) || *repeats_for > 0.0 {
                    return Outcome::Explode(*explosion);
                }
            }
            Self::Beam { .. } => return self.charge_beam(scene, seconds),
            Self::Expiry { left } => {
                *left -= seconds;
                if *left < 0.0 {
                    return Outcome::Remove;
                }
            }
            Self::OffScreen { age } => {
                *age += seconds;
                let (place, _) = scene.pose(node);
                if *age > 3.0 && (place.x.abs() > SCREEN_EDGE || place.y < SCREEN_BOTTOM) {
                    return Outcome::Remove;
                }
            }
            _ => {}
        }
        Outcome::Nothing
    }

    fn charge_beam(&mut self, scene: &Scene, seconds: f32) -> Outcome {
        let Self::Beam { left, from, to, explosion: Some(explosion) } = self else { return Outcome::Nothing };
        let was_charging = *left >= 0.0;
        *left -= seconds;
        if !was_charging || *left >= 0.0 {
            return Outcome::Nothing;
        }
        Outcome::Beam { from: scene.pose(*from).0, to: scene.pose(*to).0, explosion: *explosion }
    }

    fn apply_force(&self, node: NodeId, scene: &mut Scene, seconds: f32) {
        match self {
            Self::ConstantForce { force, relative } => {
                let rotation = scene.place(node).rotation;
                push(scene, node, flat(*force + rotation * *relative) * seconds);
            }
            Self::SteadyForce { direction, amount } => {
                let axis = match direction {
                    Direction::Right => Vec3::X,
                    Direction::Up => Vec3::Y,
                    Direction::Forward => Vec3::Z,
                };
                let toward = flat(scene.place(node).rotation * axis);
                accelerate(scene, node, toward * *amount * seconds);
            }
            Self::SteadyMove { speed } => {
                let local = &mut scene.nodes[node].local;
                local.position += local.rotation * Vec3::Z * (*speed * seconds);
                scene.carry(node);
            }
            Self::Treadmill => roll(node, scene, seconds),
            _ => {}
        }
    }

    pub fn call(&mut self, action: CallAction) {
        match (self, action) {
            (Self::Animation(animation), CallAction::PlayAnimation) => animation.play(),
            (Self::Animation(animation), CallAction::RockGo) if !animation.fell => {
                animation.fell = true;
                animation.play();
            }
            (Self::Fuse { burning, .. }, CallAction::StartCounting) => *burning = true,
            (Self::Fuse { burning, left, .. }, CallAction::Spawn) => (*burning, *left) = (true, 0.0),
            (Self::Charge { due, .. }, CallAction::Explode) => *due = true,
            (Self::Timer { left, on, .. }, CallAction::FireTimeEvent) => (*on, *left) = (true, 0.0),
            (Self::Timer { on, .. }, CallAction::StopTimeEvent) => *on = false,
            (Self::Path(path), CallAction::PlayMoves) => path.mover.can_play = true,
            _ => {}
        }
    }
}

impl SnakeMind {
    fn new(snake: &Snake, first: NodeId, random: &mut fastrand::Rng) -> Self {
        Self {
            snake: Snake { speed: snake.speed * (0.9 + random.f32() * 0.2), ..snake.clone() },
            first,
            object: None,
            target: None,
            age: 0.0,
            chased: 0.0,
            told_at: f32::NEG_INFINITY,
            offset: random.f32() * 10.0,
            pace: 0.25 + random.f32() * 1.75,
        }
    }
}

impl Path {
    fn new(mover: &PathMover, node: NodeId, first: NodeId, key: [f32; 2], scene: &Scene) -> Self {
        let origin = scene.place(node);
        let target = |target: &sf_maps::NodeId| scene.nodes[first + *target as usize].local.position;
        let stops: Vec<Vec3> = if mover.targets.is_empty() {
            mover.positions.iter().map(|stop| origin.point((*stop).into())).collect()
        } else {
            mover.targets.iter().map(target).collect()
        };
        Self {
            mover: mover.clone(),
            key,
            target: 0,
            stops: stops.into_iter().map(flat).collect(),
            wait: mover.start_delay,
            since_turn: 0.0,
            in_range: 0.0,
        }
    }
}

impl Animation {
    fn new(motion: &CodeAnimation, duration: f32, first: NodeId, base: Vec3) -> Self {
        Self {
            motion: motion.clone(),
            duration,
            first,
            base,
            delay: motion.first_delay,
            time: (motion.play_on_awake && !motion.synced).then_some(0.0),
            loops_left: 0,
            fell: false,
        }
    }

    pub fn play(&mut self) {
        self.time = Some(0.0);
        self.loops_left = self.motion.loops;
    }

    fn tick(&mut self, node: NodeId, scene: &mut Scene, seconds: f32) -> Outcome {
        let Some(time) = &mut self.time else { return Outcome::Nothing };
        if self.delay > 0.0 {
            self.delay -= seconds;
            return Outcome::Nothing;
        }
        *time += seconds;
        let progress = *time / self.duration;
        if self.motion.animates == Animated::Position {
            let moved = evaluate(&self.motion.curve, progress) * self.motion.multiplier;
            let local = &mut scene.nodes[node].local.position;
            for axis in (0..3).filter(|axis| self.motion.axes[*axis]) {
                local[axis] = self.base[axis] + moved;
            }
            scene.carry(node);
        }
        if self.motion.animates == Animated::Scale {
            let size = evaluate(&self.motion.curve, progress) * self.motion.multiplier;
            let local = &mut scene.nodes[node].local.scale;
            for axis in (0..3).filter(|axis| self.motion.axes[*axis]) {
                local[axis] = self.base[axis] * size.max(0.001);
            }
        }
        if progress < 1.0 {
            return Outcome::Nothing;
        }
        self.time = (self.motion.looping || self.loops_left > 0).then_some(0.0);
        self.loops_left -= 1;
        if self.motion.disables_object {
            scene.set_active(node, false);
        }
        Outcome::Calls(self.first, self.motion.on_end.clone())
    }
}

impl Ghost {
    fn tick(&mut self, node: NodeId, scene: &mut Scene, seconds: f32) {
        if self.start_after > 0.0 {
            self.start_after -= seconds;
            return;
        }
        self.counter += seconds;
        if let Some(faded) = &mut self.fade {
            let before = *faded;
            *faded += seconds;
            let passes = |moment: f32| before < moment && before + seconds >= moment;
            let (moves, solid_changes) = if self.on { (2.0, 2.0) } else { (3.0, 3.1) };
            if passes(moves) {
                let shift = if self.on { 0.0 } else { FADED_OUT_SHIFT };
                scene.nodes[node].local.position = self.base + Vec3::X * shift;
            }
            if passes(solid_changes) {
                scene.enable_colliders(node, self.on);
                self.fade = None;
            }
        }
        let lasts = if self.on { self.on_seconds } else { self.off_seconds };
        if self.counter > lasts {
            const FADES_FOR: f32 = 3.0;
            self.on = !self.on;
            self.counter = -FADES_FOR;
            self.fade = Some(0.0);
        }
    }
}

impl Path {
    fn tick(&mut self, node: NodeId, scene: &mut Scene, seconds: f32) {
        if self.stops.is_empty() || (!self.mover.auto && !self.mover.can_play && self.target == 0) {
            return;
        }
        self.wait -= seconds;
        if self.wait > 0.0 {
            return;
        }
        self.since_turn += seconds;
        let speed_up = self.mover.speed_up_seconds;
        let speed = ((self.since_turn - self.mover.change_delay) / speed_up.max(f32::EPSILON)).clamp(0.0, 1.0);
        let (place, _) = scene.pose(node);
        let away = self.stops[self.target] - place;
        let share = self.mover.force_multipliers.get(self.target).copied().unwrap_or(1.0);
        let pull = away.clamp_length_max(5.0) * share * speed * seconds * self.mover.force;
        accelerate(scene, node, pull * seconds);
        if away.length() >= 1.0 {
            return;
        }
        self.in_range += seconds;
        if self.in_range > self.mover.change_delay {
            (self.in_range, self.since_turn) = (0.0, 0.0);
            self.target += 1;
            if self.target >= self.stops.len() {
                self.target = 0;
                self.mover.can_play = false;
            }
        }
    }
}

impl Pillar {
    fn tick(&mut self, node: NodeId, scene: &mut Scene, seconds: f32) {
        let height = scene.nodes[node].local.position.y;
        self.velocity += (self.start + self.value - height) * seconds * 20.0;
        scene.nodes[node].local.position.y += self.velocity * seconds;
        self.velocity *= 0.8;
        scene.carry(node);
        self.since_stood_on += seconds;
        if stood_on(node, scene) {
            self.since_stood_on = 0.0;
        }
        if self.since_stood_on < 0.1 {
            self.value -= seconds * 1.5 * self.multiplier;
        }
        if self.cap != 0.0 {
            self.value = self.value.clamp(self.cap, 100.0);
        }
    }
}

fn stood_on(node: NodeId, scene: &Scene) -> bool {
    let top = scene.pose(node).0.y + PILLAR_TOP;
    let colliders = scene.descendants(node).into_iter().flat_map(|node| scene.nodes[node].colliders.clone());
    colliders.into_iter().any(|own| {
        scene.physics.contact_pairs_with(own.handle).any(|pair| {
            let other = if pair.collider1 == own.handle { pair.collider2 } else { pair.collider1 };
            let above = scene.physics.colliders[other].position().translation.y > top;
            pair.has_any_active_contact() && above && scene.is_player(other)
        })
    })
}

fn roll(node: NodeId, scene: &mut Scene, seconds: f32) {
    let place = scene.place(node);
    let forward = flat(place.rotation * Vec3::Z);
    let up = flat(place.rotation * Vec3::Y);
    let mut riding = Vec::new();
    for own in &scene.nodes[node].colliders {
        for pair in scene.physics.contact_pairs_with(own.handle).filter(|pair| pair.has_any_active_contact()) {
            let other = if pair.collider1 == own.handle { pair.collider2 } else { pair.collider1 };
            let above = (scene.physics.colliders[other].position().translation - flat(place.position)).dot(up);
            riding.extend(scene.physics.colliders[other].parent().map(|body| (body, above.signum())));
        }
    }
    for (body, side) in riding {
        let Some(body) = scene.physics.bodies.get_mut(body).filter(|body| body.is_dynamic()) else { continue };
        let drag = body.linear_damping().clamp(3.0, 10.0);
        body.set_translation(body.translation() + forward * seconds * side, true);
        body.set_linvel(body.linvel() + forward * seconds * 500.0 * side * drag * seconds, true);
    }
}

pub fn push(scene: &mut Scene, node: NodeId, impulse: Vec2) {
    if let Some(body) = scene.body_mut(node).filter(|body| body.is_dynamic()) {
        body.apply_impulse(impulse, true);
    }
}

pub fn accelerate(scene: &mut Scene, node: NodeId, velocity: Vec2) {
    if let Some(body) = scene.body_mut(node).filter(|body| body.is_dynamic()) {
        body.set_linvel(body.linvel() + velocity, true);
    }
}
