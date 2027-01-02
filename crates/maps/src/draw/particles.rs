use crate::extract::scripts;
use crate::model::Curve;
use crate::unity::{LocalPointer, Reader, Result, fail};

pub const PARTICLE_SYSTEM: i32 = 198;
const COLOR_KEYS: usize = 8;
const WHOLE_LIFE: f32 = 65535.0;

#[derive(Clone, Debug)]
pub enum Amount {
    Constant(f32),
    Curve { scale: f32, curve: Curve },
    BetweenCurves { low_scale: f32, high_scale: f32, low: Curve, high: Curve },
    Between { low: f32, high: f32 },
}

impl Amount {
    pub fn least(&self) -> f32 {
        let lowest = |scale: f32, curve: &Curve| {
            curve.keys.iter().map(|key| key.value * scale).fold(f32::INFINITY, f32::min).min(f32::MAX)
        };
        match self {
            Self::Constant(value) => *value,
            Self::Curve { scale, curve } => lowest(*scale, curve),
            Self::BetweenCurves { low_scale, low, .. } => lowest(*low_scale, low),
            Self::Between { low, .. } => *low,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Gradient {
    pub colors: Vec<(f32, [f32; 3])>,
    pub alphas: Vec<(f32, f32)>,
    pub steps: bool,
}

#[derive(Clone, Debug)]
pub enum Tint {
    Color([f32; 4]),
    Gradient(Gradient),
    BetweenColors([f32; 4], [f32; 4]),
    BetweenGradients(Gradient, Gradient),
    RandomColor(Gradient),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Sphere,
    HalfSphere,
    Cone,
    Box,
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub kind: ShapeKind,
    pub only_surface: bool,
    pub angle: f32,
    pub length: f32,
    pub sides: [f32; 3],
    pub radius: f32,
    pub arc: f32,
    pub random_direction: f32,
    pub outward_direction: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Burst {
    pub at: f32,
    pub least: i32,
    pub most: i32,
    pub cycles: i32,
    pub every: f32,
}

#[derive(Clone, Debug)]
pub struct PerAxis {
    pub axes: [Amount; 3],
    pub separate: bool,
}

#[derive(Clone, Debug)]
pub struct Limit {
    pub axes: [Amount; 3],
    pub speed: Amount,
    pub separate: bool,
    pub in_world: bool,
    pub dampen: f32,
}

#[derive(Clone, Debug)]
pub struct Noise {
    pub strength: PerAxis,
    pub frequency: f32,
    pub damping: bool,
    pub octaves: i32,
    pub octave_multiplier: f32,
    pub octave_scale: f32,
    pub quality: i32,
    pub scroll: Amount,
}

#[derive(Clone, Debug)]
pub struct Collision {
    pub dampen: Amount,
    pub bounce: Amount,
    pub energy_loss: Amount,
    pub slowest: f32,
    pub fastest: f32,
    pub radius_scale: f32,
    pub layers: u32,
    pub from_inside: bool,
}

#[derive(Clone, Debug)]
pub struct Strips {
    pub share: f32,
    pub lifetime: Amount,
    pub least_step: f32,
    pub in_world: bool,
    pub wide_as_particles: bool,
    pub long_as_particles: bool,
    pub in_their_color: bool,
    pub color_over_life: Tint,
    pub width_along: Amount,
    pub color_along: Tint,
}

#[derive(Clone, Debug)]
pub struct ParticleSystem {
    pub random_seed: u32,
    pub use_auto_random_seed: bool,
    pub seconds: f32,
    pub speed: f32,
    pub loops: bool,
    pub prewarmed: bool,
    pub plays_on_awake: bool,
    pub delay: Amount,
    pub in_world: bool,
    pub scaling: i32,
    pub start_lifetime: Amount,
    pub start_speed: Amount,
    pub start_color: Tint,
    pub start_size: PerAxis,
    pub start_rotation: PerAxis,
    pub flipped_rotation: f32,
    pub most: i32,
    pub gravity: Amount,
    pub shape: Option<Shape>,
    pub emits: bool,
    pub per_second: Amount,
    pub per_distance: Amount,
    pub bursts: Vec<Burst>,
    pub size_over_life: Option<PerAxis>,
    pub rotation_over_life: Option<PerAxis>,
    pub color_over_life: Option<Tint>,
    pub velocity: Option<(PerAxis, bool)>,
    pub inherited_velocity: Option<Amount>,
    pub force: Option<(PerAxis, bool)>,
    pub external_forces: Option<f32>,
    pub limit: Option<Limit>,
    pub noise: Option<Noise>,
    pub collision: Option<Collision>,
    pub others: Vec<Offspring>,
    pub strips: Option<Strips>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offspring {
    pub node: usize,
    pub inherits_color: bool,
    pub inherits_size: bool,
    pub inherits_rotation: bool,
}

fn amount(data: &mut Reader) -> Result<Amount> {
    let mode = data.script_u16()?;
    let [scalar, low_scalar] = data.floats()?;
    let (high, low) = (scripts::curve(data)?, scripts::curve(data)?);
    Ok(match mode {
        0 => Amount::Constant(scalar),
        1 => Amount::Curve { scale: scalar, curve: high },
        2 => Amount::BetweenCurves { low_scale: scalar, high_scale: scalar, low, high },
        3 => Amount::Between { low: low_scalar, high: scalar },
        other => return fail(format!("particle value mode {other}")),
    })
}

pub(super) fn gradient(data: &mut Reader) -> Result<Gradient> {
    let colors: Vec<[f32; 4]> = (0..COLOR_KEYS).map(|_| data.floats()).collect::<Result<_>>()?;
    let mut times = || (0..COLOR_KEYS).map(|_| data.u16()).collect::<Result<Vec<u16>>>();
    let (color_times, alpha_times) = (times()?, times()?);
    let steps = data.i32()? == 1;
    let (color_count, alpha_count) = (usize::from(data.u8()?), usize::from(data.u8()?));
    data.align();
    let share = |time: &u16| f32::from(*time) / WHOLE_LIFE;
    let keys = || colors.iter().map(|[red, green, blue, alpha]| ([*red, *green, *blue], *alpha));
    Ok(Gradient {
        colors: color_times.iter().map(share).zip(keys().map(|key| key.0)).take(color_count).collect(),
        alphas: alpha_times.iter().map(share).zip(keys().map(|key| key.1)).take(alpha_count).collect(),
        steps,
    })
}

fn tint(data: &mut Reader) -> Result<Tint> {
    let mode = data.script_u16()?;
    let (low_color, high_color) = (data.floats()?, data.floats()?);
    let (high, low) = (gradient(data)?, gradient(data)?);
    Ok(match mode {
        0 => Tint::Color(high_color),
        1 => Tint::Gradient(high),
        2 => Tint::BetweenColors(low_color, high_color),
        3 => Tint::BetweenGradients(low, high),
        4 => Tint::RandomColor(high),
        other => return fail(format!("particle colour mode {other}")),
    })
}

fn axes(data: &mut Reader) -> Result<[Amount; 3]> {
    Ok([amount(data)?, amount(data)?, amount(data)?])
}

fn per_axis(data: &mut Reader) -> Result<PerAxis> {
    Ok(PerAxis { axes: axes(data)?, separate: data.script_bool()? })
}

fn shape(data: &mut Reader) -> Result<Shape> {
    let (kind, only_surface) = match data.i32()? {
        0 => (ShapeKind::Sphere, false),
        1 => (ShapeKind::Sphere, true),
        2 => (ShapeKind::HalfSphere, false),
        3 => (ShapeKind::HalfSphere, true),
        4 => (ShapeKind::Cone, false),
        5 => (ShapeKind::Box, false),
        7 => (ShapeKind::Cone, true),
        other => return fail(format!("particle emitter shape {other}")),
    };
    let [angle, length] = data.floats()?;
    let sides = data.floats()?;
    let mut round = || -> Result<f32> {
        let size = data.f32()?;
        data.i32()?;
        data.f32()?;
        amount(data)?;
        Ok(size)
    };
    let (radius, arc) = (round()?, round()?);
    data.i32()?;
    for _ in 0..3 {
        data.pointer()?;
    }
    data.floats::<3>()?;
    data.bytes(4)?;
    let [random_direction, outward_direction] = data.floats()?;
    Ok(Shape { kind, only_surface, angle, length, sides, radius, arc, random_direction, outward_direction })
}

fn burst(data: &mut Reader) -> Result<Burst> {
    Ok(Burst { at: data.f32()?, least: data.i32()?, most: data.i32()?, cycles: data.i32()?, every: data.f32()? })
}

fn noise(data: &mut Reader) -> Result<Noise> {
    let strength = per_axis(data)?;
    let (frequency, damping, octaves) = (data.f32()?, data.script_bool()?, data.i32()?);
    let [octave_multiplier, octave_scale] = data.floats()?;
    let (quality, scroll) = (data.i32()?, amount(data)?);
    axes(data)?;
    Ok(Noise { strength, frequency, damping, octaves, octave_multiplier, octave_scale, quality, scroll })
}

fn unused_by_the_game(data: &mut Reader, name: &str) -> Result<()> {
    if data.script_bool()? { fail(format!("particles use {name}, which is not read")) } else { Ok(()) }
}

fn skip_modules_by_speed(data: &mut Reader) -> Result<()> {
    unused_by_the_game(data, "size by speed")?;
    axes(data)?;
    data.floats::<2>()?;
    data.script_bool()?;
    unused_by_the_game(data, "rotation by speed")?;
    axes(data)?;
    data.script_bool()?;
    data.floats::<2>()?;
    unused_by_the_game(data, "colour by speed")?;
    tint(data)?;
    data.floats::<2>().map(|_| ())
}

fn skip_sprite_sheet(data: &mut Reader) -> Result<()> {
    unused_by_the_game(data, "a sprite sheet")?;
    amount(data)?;
    amount(data)?;
    data.bytes(8 * 4)?;
    data.script_bool().map(|_| ())
}

fn collision(data: &mut Reader) -> Result<Option<Collision>> {
    const WITH_THE_WORLD: i32 = 1;
    let on = data.script_bool()?;
    let kind = data.i32()?;
    data.bytes(4)?;
    for _ in 0..6 {
        data.pointer()?;
    }
    let [dampen, bounce, energy_loss] = [amount(data)?, amount(data)?, amount(data)?];
    let [slowest, fastest, radius_scale] = data.floats()?;
    let layers = data.u32()?;
    data.bytes(3 * 4)?;
    let [_sends_messages, _with_bodies, from_inside] = [data.flag()?, data.flag()?, data.flag()?];
    data.align();
    if on && kind != WITH_THE_WORLD {
        return fail("particles that collide with planes");
    }
    Ok(on.then_some(Collision { dampen, bounce, energy_loss, slowest, fastest, radius_scale, layers, from_inside }))
}

fn offspring(data: &mut Reader, owner: impl Fn(LocalPointer) -> Result<Option<usize>>) -> Result<Vec<Offspring>> {
    let _notices_triggers = data.script_bool()?;
    for _ in 0..6 {
        data.pointer()?;
    }
    data.bytes(5 * 4)?;
    let on = data.script_bool()?;
    let others = data.list(|data| {
        const AT_BIRTH: i32 = 0;
        let node = owner(data.pointer()?)?;
        let moment = data.i32()?;
        if on && moment != AT_BIRTH {
            return fail(format!("particles made at moment {moment}"));
        }
        let inherits = data.i32()?;
        let [inherits_color, inherits_size, inherits_rotation] = [1, 2, 4].map(|bit| inherits & bit != 0);
        Ok(node.map(|node| Offspring { node, inherits_color, inherits_size, inherits_rotation }))
    })?;
    Ok(if on { others.into_iter().flatten().collect() } else { vec![] })
}

fn skip_lights(data: &mut Reader) -> Result<()> {
    let on = data.script_bool()?;
    data.f32()?;
    data.pointer()?;
    for _ in 0..4 {
        data.flag()?;
    }
    data.align();
    amount(data)?;
    amount(data)?;
    data.i32()?;
    if on { fail("particles that give light") } else { Ok(()) }
}

fn strips(data: &mut Reader) -> Result<Option<Strips>> {
    let on = data.script_bool()?;
    let share = data.f32()?;
    let lifetime = amount(data)?;
    let least_step = data.f32()?;
    let texture_mode = data.i32()?;
    let [in_world, die_with_particles, wide_as_particles, long_as_particles, in_their_color] =
        [data.flag()?, data.flag()?, data.flag()?, data.flag()?, data.flag()?];
    data.align();
    let (color_over_life, width_along, color_along) = (tint(data)?, amount(data)?, tint(data)?);
    if on && texture_mode != 0 {
        return fail(format!("the trails of particles with texture mode {texture_mode}"));
    }
    if on && !die_with_particles {
        return fail("trails that outlive their particles");
    }
    Ok(on.then_some(Strips {
        share,
        lifetime,
        least_step,
        in_world,
        wide_as_particles,
        long_as_particles,
        in_their_color,
        color_over_life,
        width_along,
        color_along,
    }))
}

pub fn particle_system(
    mut data: Reader,
    owner: impl Fn(LocalPointer) -> Result<Option<usize>>,
) -> Result<ParticleSystem> {
    let data = &mut data;
    data.pointer()?;
    let [seconds, speed] = data.floats()?;
    let [loops, prewarmed, plays_on_awake, use_auto_random_seed] =
        [data.flag()?, data.flag()?, data.flag()?, data.flag()?];
    let delay = amount(data)?;
    let in_world = data.i32()? == 1;
    data.pointer()?;
    let scaling = data.i32()?;
    let random_seed = data.i32()?.cast_unsigned();
    data.script_bool()?;
    let (start_lifetime, start_speed, start_color) = (amount(data)?, amount(data)?, tint(data)?);
    let (size, rotation) = (axes(data)?, axes(data)?);
    let (flipped_rotation, most) = (data.f32()?, data.i32()?);
    let (size_3d, rotation_3d) = (data.flag()?, data.flag()?);
    data.align();
    let gravity = amount(data)?;
    let on = data.script_bool()?;
    let shape = on.then_some(shape(data)?);
    let emits = data.script_bool()?;
    let (per_second, per_distance) = (amount(data)?, amount(data)?);
    data.i32()?;
    let bursts = data.list(burst)?;
    let on = data.script_bool()?;
    let size_over_life = on.then_some(per_axis(data)?);
    let on = data.script_bool()?;
    let rotation_over_life = on.then_some(per_axis(data)?);
    let on = data.script_bool()?;
    let color_over_life = on.then_some(tint(data)?);
    skip_sprite_sheet(data)?;
    let on = data.script_bool()?;
    let velocity = PerAxis { axes: axes(data)?, separate: true };
    let velocity = on.then_some((velocity, data.script_bool()?));
    let on = data.script_bool()?;
    let (mode, inherited) = (data.i32()?, amount(data)?);
    if on && mode != 0 {
        return fail(format!("particles inherit velocity in mode {mode}"));
    }
    let inherited_velocity = on.then_some(inherited);
    let on = data.script_bool()?;
    let force = PerAxis { axes: axes(data)?, separate: true };
    let force = on.then_some((force, data.flag()?));
    data.flag()?;
    data.align();
    let on = data.script_bool()?;
    let external_forces = on.then_some(data.f32()?);
    let on = data.script_bool()?;
    let (axes, speed_limit) = (axes(data)?, amount(data)?);
    let (separate, limit_in_world) = (data.flag()?, data.flag()?);
    data.align();
    let limit = Limit { axes, speed: speed_limit, separate, in_world: limit_in_world, dampen: data.f32()? };
    let limit = on.then_some(limit);
    let on = data.script_bool()?;
    let noise = on.then_some(noise(data)?);
    skip_modules_by_speed(data)?;
    Ok(ParticleSystem {
        random_seed,
        use_auto_random_seed,
        seconds,
        speed,
        loops,
        prewarmed,
        plays_on_awake,
        delay,
        in_world,
        scaling,
        start_lifetime,
        start_speed,
        start_color,
        start_size: PerAxis { axes: size, separate: size_3d },
        start_rotation: PerAxis { axes: rotation, separate: rotation_3d },
        flipped_rotation,
        most,
        gravity,
        shape,
        emits,
        per_second,
        per_distance,
        bursts,
        size_over_life,
        rotation_over_life,
        color_over_life,
        velocity,
        inherited_velocity,
        force,
        external_forces,
        limit,
        noise,
        collision: collision(data)?,
        others: offspring(data, owner)?,
        strips: {
            skip_lights(data)?;
            strips(data)?
        },
    })
}
