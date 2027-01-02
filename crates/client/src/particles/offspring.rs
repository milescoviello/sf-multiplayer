use glam::{Affine3A, Mat3A, Vec3};
use sf_maps::UnityRandom;
use sf_maps::draw::{Offspring, ParticleSystem};

use super::colors::{Color, multiplied};
use super::emission::{Births, Emission};
use super::{Cradle, Emitter, FIXED_STEP, amount};

#[derive(Clone, Debug)]
pub struct Brood {
    number: usize,
    system: ParticleSystem,
    waits: f32,
    length: f32,
}

#[derive(Clone, Debug)]
pub struct Conceived {
    brood: usize,
    place: Vec3,
    moves: Vec3,
    size: Vec3,
    color: Color,
    births: Births,
    left: f32,
}

/// The engine turns offspring to where its parent flies, and upward the less the more that is along z.
fn heading(way: Vec3) -> Mat3A {
    let Some(forward) = way.try_normalize() else { return Mat3A::IDENTITY };
    let level = forward.z.abs();
    let Some(right) = (Vec3::Y * level + Vec3::Z * (1.0 - level)).cross(forward).try_normalize() else {
        return Mat3A::IDENTITY;
    };
    Mat3A::from_cols(right.into(), forward.cross(right).into(), forward.into())
}

impl Emitter {
    pub fn raise(&mut self, number: usize, child: &mut Self) {
        child.leave_births_to_another();
        let waits = amount(&child.system.delay, 0.0, UnityRandom::new(child.seed.cast_signed()).value());
        let length = if child.system.loops { f32::MAX } else { child.system.seconds };
        self.broods.push(Brood { number, system: child.system.clone(), waits, length });
    }

    fn leave_births_to_another(&mut self) {
        self.system.plays_on_awake = false;
        self.stop();
    }

    pub(super) fn conceive(&mut self, first: usize, step_of: impl Fn(usize) -> f32) {
        let there = self.placed();
        for (place, brood) in self.broods.iter().enumerate() {
            for (index, parent) in self.particles[first..].iter_mut().enumerate() {
                let (age, step) = (parent.age() - brood.waits, step_of(index));
                if !(0.0..brood.length).contains(&age) {
                    continue;
                }
                parent.owed_to_offspring.resize(self.broods.len(), 0.0);
                let moves = there.transform_vector3(parent.moving);
                let mut emission = Emission::new(self.seed).owing(parent.owed_to_offspring[place]);
                let along = emission.along_the_way(&brood.system, moves.length(), [age, step, brood.length]);
                let over_time = emission.over_time(&brood.system, [(age - step).max(0.0), age], brood.length);
                parent.owed_to_offspring[place] = emission.owed;
                for births in [along, Births { seconds: step, ..over_time }] {
                    if births.all > 0 {
                        self.conceived.push(Conceived {
                            brood: brood.number,
                            place: there.transform_point3(parent.position),
                            moves,
                            size: parent.start_size,
                            color: parent.start_color,
                            births,
                            left: self.waits_for_a_step,
                        });
                    }
                }
            }
        }
    }

    pub fn conceived(&mut self, brood: usize) -> Vec<Conceived> {
        self.conceived.extract_if(.., |conceived| conceived.brood == brood).collect()
    }

    pub fn give_birth(&mut self, conceived: &Conceived, how: &Offspring) {
        if !self.is_on || !self.system.emits {
            return;
        }
        let births = Births { time: conceived.births.time % self.system.seconds, ..conceived.births };
        let turned = Affine3A { matrix3: heading(conceived.moves), translation: conceived.place.into() };
        let back = self.placed().inverse();
        let frame = back * turned * Affine3A::from_scale(self.scale);
        let moves = back.transform_vector3(conceived.moves);
        let first = self.bear(&births, &Cradle { frame, moves, is_in_world: true });
        for born in &mut self.particles[first..] {
            if how.inherits_size {
                born.start_size *= conceived.size;
            }
            if how.inherits_color {
                born.start_color = multiplied(born.start_color, conceived.color);
            }
        }
        self.set_out(first, &births, moves);
        let mut left = conceived.left;
        while FIXED_STEP <= left && first < self.particles.len() {
            left -= FIXED_STEP;
            self.advance(first, FIXED_STEP);
        }
        self.join(first);
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Quat, Vec3};
    use sf_maps::draw::{Amount, Burst, Limit, Offspring, ParticleSystem, PerAxis, Shape, ShapeKind};

    use super::super::Emitter;
    use super::super::tests::{AIR, rain};
    use crate::particles::Obstacles;

    const SMALL_BALL: Shape = Shape {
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

    fn between(low: f32, high: f32) -> Amount {
        Amount::Between { low, high }
    }

    fn pieces() -> ParticleSystem {
        let still = || Amount::Constant(1.0);
        let limit = Limit {
            axes: [still(), still(), still()],
            speed: Amount::Constant(0.0),
            separate: false,
            in_world: false,
            dampen: 0.1,
        };
        let sides = [between(-5.0, 5.0), between(-10.0, 35.0), between(-25.0, 25.0)];
        ParticleSystem {
            seconds: 4.0,
            loops: false,
            in_world: false,
            start_lifetime: between(0.5, 1.0),
            start_size: PerAxis { axes: [between(0.5, 1.5), still(), still()], separate: false },
            gravity: Amount::Constant(0.5),
            shape: Some(SMALL_BALL),
            per_second: Amount::Constant(0.0),
            bursts: vec![Burst { at: 0.0, least: 7, most: 8, cycles: 1, every: 0.01 }],
            velocity: Some((PerAxis { axes: sides, separate: true }, true)),
            limit: Some(limit),
            ..rain()
        }
    }

    fn smoke() -> ParticleSystem {
        let turned = || between(std::f32::consts::TAU, 0.0);
        ParticleSystem {
            seconds: 5.0,
            in_world: false,
            start_lifetime: between(0.5, 1.0),
            start_rotation: PerAxis { axes: [turned(), turned(), turned()], separate: true },
            gravity: Amount::Constant(0.0),
            shape: Some(SMALL_BALL),
            per_second: Amount::Constant(0.0),
            per_distance: Amount::Constant(3.0),
            inherited_velocity: Some(Amount::Constant(0.1)),
            ..rain()
        }
    }

    #[test]
    fn an_explosion_leaves_the_smoke_of_the_game() {
        const RECORDED: [(usize, u32, [u32; 4]); 4] = [
            (0, 0xf189_5eea, [0x3dca_d657, 0x3eec_7cc2, 0xbe84_99db, 0x3f8d_4f66]),
            (1, 0x7311_70cd, [0x3d82_ce7d, 0x3f09_d0a4, 0x3ed1_f48a, 0x3f91_f856]),
            (17, 0xf6fb_2ea2, [0x3e23_c677, 0x3fbb_6cd6, 0x3f8f_6a0d, 0x3f91_f856]),
            (33, 0x9969_3a04, [0x3ac4_40f4, 0xbe83_4417, 0xbfb1_8348, 0x3f0f_97da]),
        ];
        let turn = Quat::from_xyzw(0.0, 1.053_671_2e-7, -1.896_608_1e-7, 1.0);
        let place = Affine3A::from_quat(turn);
        let [mut parent, mut child] = [pieces(), smoke()].map(|system| Emitter::new(system, place, Vec3::ONE, AIR, 0));
        child.play_from(6);
        parent.raise(0, &mut child);
        parent.play_from(5);
        let how = Offspring { node: 0, inherits_color: false, inherits_size: true, inherits_rotation: false };
        for _ in 0..5 {
            parent.step(1.0 / 60.0, Vec3::ZERO, &Obstacles::default());
            for conceived in parent.conceived(0) {
                child.give_birth(&conceived, &how);
            }
            child.step(1.0 / 60.0, Vec3::ZERO, &Obstacles::default());
        }
        assert_eq!([&parent, &child].map(|own| own.particles.len()), [8, 34]);
        for (number, seed, recorded) in RECORDED {
            let [x, y, z, size] = recorded.map(f32::from_bits);
            let particle = &child.particles[number];
            assert_eq!(particle.seed, seed, "particle {number}");
            assert!(particle.position.abs_diff_eq(Vec3::new(x, y, z), 2e-6), "{number} at {}", particle.position);
            assert!((particle.start_size.x - size).abs() < 2e-6, "{number} is {}", particle.start_size.x);
        }
    }
}
