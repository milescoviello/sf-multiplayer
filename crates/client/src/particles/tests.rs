use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Affine3A, Quat, Vec3};
use sf_maps::draw::{
    Amount, Burst, Collision, Noise, ParticleLook, ParticleShape, ParticleSystem, PerAxis, Shape, ShapeKind, Tint,
};
use sf_maps::{Curve, Key};
use sf_physics::Form;
use sf_physics::math::{self, Transform};

use super::{Air, Carrier, Emitter, Obstacles, Particle, across};

const GRAVITY: f32 = -20.0;
pub(super) const AIR: Air = Air { gravity: GRAVITY, wind: Vec3::ZERO };

pub(crate) fn billboard() -> ParticleLook {
    ParticleLook {
        enabled: true,
        shape: ParticleShape::Billboard,
        material: None,
        material_of_strips: None,
        mesh: None,
        largest_share_of_screen: 1.0,
        stretch_by_speed: 0.0,
        stretch: 0.0,
        pivot: [0.0; 3],
        layer: 0,
        order: 0,
    }
}

pub(crate) fn rain() -> ParticleSystem {
    let same = |value| PerAxis { axes: [0; 3].map(|_| Amount::Constant(value)), separate: false };
    ParticleSystem {
        random_seed: 0,
        use_auto_random_seed: true,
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

fn run(seed: u32, seconds: f32) -> Emitter {
    let mut emitter = Emitter::new(rain(), Affine3A::IDENTITY, Vec3::ONE, AIR, seed);
    for _ in 0..(seconds * 60.0) as usize {
        emitter.step(1.0 / 60.0, Vec3::ZERO, &Obstacles::default());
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
    let oldest = emitter.particles.iter().max_by(|a, b| a.age().total_cmp(&b.age())).expect("a particle");
    let fallen = 0.5 * -GRAVITY * oldest.age() * oldest.age();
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
    let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    for step in 1..=20_u8 {
        emitter.follow(Affine3A::from_translation(Vec3::Z * f32::from(step)));
        emitter.step(0.02, Vec3::ZERO, &Obstacles::default());
    }
    assert_eq!(emitter.particles.len(), 19 * 3, "the delay only holds back what comes with time");
    let mut places: Vec<f32> = emitter.particles.iter().map(|particle| particle.position.z).collect();
    places.sort_by(f32::total_cmp);
    assert!(places.windows(2).all(|pair| (pair[1] - pair[0] - 1.0 / 3.0).abs() < 1e-3), "{places:?}");
}

#[test]
fn one_on_a_body_goes_by_the_speed_of_the_body_and_its_way_against_it() {
    let system = ParticleSystem { per_second: Amount::Constant(0.0), per_distance: Amount::Constant(10.0), ..rain() };
    let born = |speed: f32, own_way: f32| {
        let mut emitter = Emitter::new(system.clone(), Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
        for step in 0..=10_u8 {
            let body = Vec3::Z * 40.0 * f32::from(step);
            emitter.follow(Affine3A::from_translation(body + Vec3::Y * own_way * f32::from(step)));
            emitter.hang_on(Some(Carrier { at: body, speed: Vec3::Z * speed }));
            emitter.step(0.02, Vec3::ZERO, &Obstacles::default());
        }
        emitter.particles.len()
    };
    assert_eq!([born(0.0, 0.0), born(0.0, 0.255), born(51.0, 0.0)], [0, 25, 112]);
}

#[test]
fn a_switched_off_one_loses_its_particles_and_starts_again_where_it_is_switched_on() {
    let system = ParticleSystem { prewarmed: true, seconds: 3.0, per_distance: Amount::Constant(3.0), ..rain() };
    let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    let living = emitter.particles.len();
    assert!(living > 90, "{living} of a full rain");
    emitter.switch(false);
    for scale in [0.0, 1.0] {
        let away = Affine3A::from_translation(Vec3::Z * 50.0) * Affine3A::from_scale(Vec3::splat(scale));
        emitter.follow(away);
        emitter.step(1.0, Vec3::ZERO, &Obstacles::default());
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
    let emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    assert!(emitter.particles.len().abs_diff(100) <= 3, "{}", emitter.particles.len());
}

fn floor() -> Obstacles {
    let half = math::Vec3::from_array([100.0, 0.5, 100.0]);
    let place = Transform { rotation: math::Quat::IDENTITY, position: math::Vec3::from_array([0.0, -5.0, 0.0]) };
    Obstacles::from_iter([(Form::Box { half }, place)])
}

fn melts() -> Collision {
    let [all, nothing] = [1.0, 0.0].map(Amount::Constant);
    Collision {
        dampen: all.clone(),
        bounce: nothing,
        energy_loss: all,
        slowest: 0.0,
        fastest: 10_000.0,
        radius_scale: 0.1,
        layers: u32::MAX,
        from_inside: true,
    }
}

#[test]
fn flakes_melt_on_the_floor_while_the_snow_warms_up() {
    let falls = |collision| {
        let system = ParticleSystem { prewarmed: true, collision, ..rain() };
        let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
        emitter.step(0.0, Vec3::ZERO, &floor());
        emitter.particles
    };
    let is_above = |particle: &Particle| particle.position.y > -4.5;
    let (falling, melting) = (falls(None), falls(Some(melts())));
    assert!(falling.iter().any(|particle| !is_above(particle)));
    assert!(melting.iter().all(is_above));
    let flies = |particle: &&Particle| is_above(particle) && particle.life() < 1.0;
    assert_eq!(melting.iter().filter(flies).count(), falling.iter().filter(flies).count());
    assert_eq!(melting.len() - melting.iter().filter(flies).count(), 1, "what just melted stays for one frame");
}

#[test]
fn a_long_frame_lets_flakes_melt_in_each_of_its_steps() {
    let system = ParticleSystem { collision: Some(melts()), ..rain() };
    let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    emitter.step(2.0, Vec3::ZERO, &floor());
    assert!(!emitter.particles.is_empty());
    assert!(emitter.particles.iter().all(|particle| particle.position.y > -4.5));
}

#[test]
fn one_angle_is_the_last_of_three_and_turns_around_an_axis_across_the_way() {
    let [none, quarter] = [0.0, FRAC_PI_2].map(Amount::Constant);
    let turned = |separate: bool| {
        let start_rotation = PerAxis { axes: [none.clone(), none.clone(), quarter.clone()], separate };
        let system = ParticleSystem { start_rotation, prewarmed: true, ..rain() };
        let emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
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
    let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    for flames in 1..=3 {
        emitter.play();
        emitter.step(0.05, Vec3::ZERO, &Obstacles::default());
        assert_eq!(emitter.particles.len(), flames);
    }
}

#[test]
fn a_flame_has_the_particles_of_the_game() {
    const FRAME: f32 = f32::from_bits(0x3c88_8889);
    const RECORDED: [(usize, u32, [u32; 7]); 4] = [
        (0, 0xb16a_1020, [0xbb80_cc4b, 0x3c3e_1e5a, 0xbcaf_8c3e, 0x3c91_6a5e, 0x3cb2_8092, 0xbcc8_c5aa, 0x3d20_5545]),
        (1, 0xa637_19ba, [0xbceb_7644, 0x3a74_ee84, 0x3a5a_a6c9, 0xbc2c_15f0, 0x3bd6_22f6, 0xb9a7_b488, 0x3d34_84e8]),
        (4, 0x8650_98ce, [0x39e0_ddd2, 0x3b82_ed64, 0xbbf1_9edf, 0x3c41_8707, 0x3bea_80b8, 0xbbdc_6422, 0x3d1a_c918]),
        (10, 0x4e3b_22fb, [0x3bcd_0928, 0x3a8e_b35f, 0x3abc_b09b, 0x3d30_2d27, 0x3bf5_3af2, 0x3c22_2197, 0x3d38_23de]),
    ];
    let between = |low, high| Amount::Between { low, high };
    let same = |amount: Amount| PerAxis { axes: [0; 3].map(|_| amount.clone()), separate: false };
    let shape = Shape {
        kind: ShapeKind::Sphere,
        only_surface: false,
        angle: 0.0,
        length: 0.0,
        sides: [0.0; 3],
        radius: 0.01,
        arc: 360.0,
        random_direction: 0.0,
        outward_direction: 0.0,
    };
    let noise = Noise {
        strength: same(Amount::Constant(0.02)),
        frequency: 0.5,
        damping: true,
        octaves: 2,
        octave_multiplier: 0.5,
        octave_scale: 1.0,
        quality: 2,
        scroll: Amount::Constant(1.0),
    };
    let system = ParticleSystem {
        seconds: 3.0,
        speed: 3.0,
        in_world: false,
        start_lifetime: Amount::Constant(4.0),
        start_speed: between(0.0, 0.05),
        start_size: same(between(0.03, 0.05)),
        start_rotation: PerAxis { separate: true, ..same(between(TAU, 0.0)) },
        gravity: Amount::Constant(0.0),
        shape: Some(shape),
        per_second: Amount::Constant(15.0),
        noise: Some(noise),
        ..rain()
    };
    let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    emitter.play_from(3);
    for _ in 0..15 {
        emitter.step(FRAME, Vec3::ZERO, &Obstacles::default());
    }
    assert_eq!(emitter.particles.len(), 11);
    for (number, seed, wanted) in RECORDED {
        let particle = &emitter.particles[number];
        let [x, y, z] = particle.position.to_array();
        let [along, up, aside] = particle.velocity.to_array();
        let found = [x, y, z, along, up, aside, particle.start_size.x].map(f32::to_bits);
        assert_eq!((particle.seed, found), (seed, wanted), "particle {number} at {}", particle.position);
    }
}

#[test]
fn a_prewarmed_one_has_the_particles_of_the_game_in_their_order() {
    const FRAME: f32 = f32::from_bits(0x3c88_8889);
    const SEEDS: [u32; 5] = [0x1202_346f, 0x04ec_2a6a, 0x8650_98ce, 0xe2a0_c647, 0x29f2_98ad];
    const LEFT: [u32; 5] = [0x3e08_886c, 0x3f3b_bbb2, 0x3eaa_aa9a, 0x3f08_8880, 0x3f6e_eee4];
    let system = ParticleSystem {
        seconds: 2.0,
        speed: 5.0,
        prewarmed: true,
        in_world: false,
        start_lifetime: Amount::Constant(1.0),
        start_size: PerAxis { separate: true, ..rain().start_size },
        gravity: Amount::Constant(0.0),
        per_second: Amount::Constant(5.0),
        ..rain()
    };
    let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    emitter.play_from(3);
    for _ in 0..20 {
        emitter.step(FRAME, Vec3::ZERO, &Obstacles::default());
    }
    let found = emitter.particles.iter().map(|particle| (particle.seed, particle.lifetime() - particle.age()));
    for ((seed, left), wanted) in found.zip(SEEDS.into_iter().zip(LEFT.map(f32::from_bits))) {
        assert_eq!(seed, wanted.0);
        assert!((left - wanted.1).abs() < 1e-6, "{left} left for {}", wanted.1);
    }
    assert_eq!(emitter.particles.len(), SEEDS.len());
}

#[test]
fn a_bullet_that_comes_warmed_up_has_the_glow_of_the_game() {
    const SEED_OF_THE_GAME: u32 = 712_313_478;
    let glow = ParticleSystem {
        random_seed: 1,
        use_auto_random_seed: false,
        prewarmed: true,
        in_world: false,
        seconds: 5.0,
        start_lifetime: Amount::Constant(0.25),
        per_second: Amount::Constant(4.1),
        gravity: Amount::Constant(0.0),
        ..rain()
    };
    let mut emitter = Emitter::new(glow, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
    emitter.step(1.0 / 60.0, Vec3::ZERO, &Obstacles::default());
    let left = |own: &Particle| (1.0 - own.life()) / own.one_over_lifetime;
    let found: Vec<_> = emitter.particles.iter().map(|own| (own.seed, left(own).to_bits())).collect();
    assert_eq!(found, [(SEED_OF_THE_GAME, 0x3e6e_e888)]);
}

#[test]
fn the_same_seed_gives_the_same_particles() {
    let places = |seed| run(seed, 3.0).particles.iter().map(|particle| particle.position).collect::<Vec<_>>();
    assert_eq!(places(7), places(7));
}

#[test]
fn a_system_with_a_seed_of_its_own_always_plays_the_same() {
    let born = |use_auto_random_seed: bool, drawn: u32| {
        let system =
            ParticleSystem { random_seed: 1, use_auto_random_seed, per_second: Amount::Constant(300.0), ..rain() };
        let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, drawn);
        emitter.step(0.1, Vec3::ZERO, &Obstacles::default());
        emitter.particles.iter().map(|particle| particle.seed).collect::<Vec<_>>()
    };
    assert_eq!(born(false, 2), born(false, 3));
    assert_ne!(born(true, 2), born(true, 3));
}
