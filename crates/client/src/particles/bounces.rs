use glam::Vec3;
use sf_maps::draw::{Amount, Collision};

use super::collisions::{Ball, Met, Obstacles};
use super::random::{LANES, Lanes};
use super::{Emitter, Particle, amount, bury};

#[derive(Clone, Copy, Debug)]
struct Answer {
    bounce: f32,
    energy_loss: f32,
    dampen: f32,
}

impl Answer {
    /// The engine draws for four hits at once, and asks the curves for their start, however old a particle is.
    fn four(collision: &Collision, random: &mut Lanes) -> [Self; LANES] {
        let mut drawn = |of: &Amount| random.values().map(|share| amount(of, 0.0, share));
        let (bounces, losses, dampens) =
            (drawn(&collision.bounce), drawn(&collision.energy_loss), drawn(&collision.dampen));
        std::array::from_fn(|lane| Self { bounce: bounces[lane], energy_loss: losses[lane], dampen: dampens[lane] })
    }

    fn turn_back(self, way: Vec3, facing: Vec3) -> Vec3 {
        let twice = (facing.x * way.x + facing.y * way.y + facing.z * way.z) * -2.0;
        let kept = (way + facing * twice) * (1.0 - self.dampen);
        let away = kept.z * facing.z + kept.x * facing.x + kept.y * facing.y;
        kept - facing * away * (1.0 - self.bounce)
    }
}

impl Emitter {
    fn hits(&self, collision: &Collision, obstacles: &Obstacles) -> Vec<(usize, Met)> {
        const A_BIT_AWAY: f32 = 1e-6;
        let there = self.placed();
        let back = there.inverse();
        let hit = |(index, particle): (usize, &Particle)| {
            let to = there.transform_point3(particle.position);
            let from = to - there.transform_vector3(particle.came_by);
            let radius = particle.start_size.max_element() * collision.radius_scale * 0.5;
            let ball = Ball { radius, layers: collision.layers, notices_what_it_is_in: collision.from_inside };
            let Met { at, facing } = obstacles.first_between(from, to, ball)?;
            let at = back.transform_point3(at + facing * (radius + A_BIT_AWAY));
            let facing = if self.system.in_world { facing } else { self.turn.inverse() * facing };
            Some((index, Met { at, facing }))
        };
        self.particles.iter().enumerate().filter_map(hit).collect()
    }

    pub(super) fn collide(&mut self, obstacles: &Obstacles) {
        let Some(collision) = self.system.collision.clone() else { return };
        for hits in self.hits(&collision, obstacles).chunks(LANES) {
            let answers = Answer::four(&collision, &mut self.bounces);
            for ((index, Met { at, facing }), answer) in hits.iter().zip(answers) {
                let particle = &mut self.particles[*index];
                let speed = particle.moving.length_squared();
                let carried = particle.moving - particle.velocity;
                particle.position = answer.turn_back(particle.position - *at, *facing) + *at;
                particle.velocity = answer.turn_back(particle.moving, *facing) - carried;
                let aged = particle.percent + answer.energy_loss * Particle::WHOLE_LIFE;
                particle.percent = aged.min(Particle::WHOLE_LIFE);
                if speed < collision.slowest * collision.slowest || speed > collision.fastest * collision.fastest {
                    particle.percent = f32::INFINITY;
                }
            }
        }
        bury(&mut self.particles, 0, 1);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use sf_maps::draw::{Amount, Collision};

    use super::super::random::Lanes;
    use super::Answer;

    #[test]
    fn a_ball_loses_what_it_does_not_bounce_back() {
        let answer = Answer { bounce: 0.5, energy_loss: 0.0, dampen: 0.25 };
        assert_eq!(answer.turn_back(Vec3::new(0.0, -4.0, 8.0), Vec3::Y), Vec3::new(0.0, 1.5, 6.0));
    }

    #[test]
    fn hits_share_their_dice_in_fours_and_every_amount_has_its_own() {
        let collision = Collision {
            dampen: Amount::Between { low: 0.0, high: 1.0 },
            bounce: Amount::Between { low: 1.0, high: 3.0 },
            energy_loss: Amount::Between { low: 0.0, high: 0.0 },
            slowest: 0.0,
            fastest: 100.0,
            radius_scale: 1.0,
            layers: 0,
            from_inside: false,
        };
        let (mut random, mut same) = (Lanes::new(7), Lanes::new(7));
        let answers = Answer::four(&collision, &mut random);
        let [bounces, _, dampens] = [same.values(), same.values(), same.values()];
        assert_eq!(answers.map(|answer| answer.bounce), bounces.map(|share| 1.0 + 2.0 * share));
        assert_eq!(answers.map(|answer| answer.dampen), dampens);
        assert_eq!(random.values(), same.values());
    }
}
