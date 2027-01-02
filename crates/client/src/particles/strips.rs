use glam::Vec3;
use sf_maps::draw::ParticleShape;

use super::random::{Module, drawn};
use super::{Emitter, Particle, amount, colors};
use crate::figure::Outline;
use crate::line::{CameraMatrices, Line};

#[derive(Clone, Copy, Debug)]
pub struct Left {
    pub(super) at: Vec3,
    since: f32,
}

pub struct Strip {
    pub outline: Outline,
    pub color: [f32; 4],
}

impl Emitter {
    pub(super) fn leave_strips(&mut self, step: f32) {
        let Some(strips) = &self.system.strips else { return };
        self.strips_time += step;
        for index in 0..self.particles.len() {
            let particle = &self.particles[index];
            let (life, seed) = (particle.life(), particle.seed);
            let size = if strips.long_as_particles { self.size(particle).max_element() } else { 1.0 };
            let lasts = amount(&strips.lifetime, life, drawn(seed, Module::StripLifetime)) * size * particle.lifetime();
            let at =
                if strips.in_world { self.placed().transform_point3(particle.position) } else { particle.position };
            let has_one = strips.share != 0.0 && drawn(seed, Module::HasStrip) <= strips.share;
            let strip = &mut self.particles[index].strip;
            while strip.front().is_some_and(|oldest| self.strips_time > lasts + oldest.since) {
                strip.pop_front();
            }
            let is_away = |newest: &Left| newest.at.distance_squared(at) > strips.least_step * strips.least_step;
            if has_one && strip.back().is_none_or(is_away) {
                strip.push_back(Left { at, since: self.strips_time });
            }
        }
    }

    pub fn strips(&self, shape: ParticleShape, camera: &CameraMatrices) -> impl Iterator<Item = Strip> {
        let own = self.system.strips.iter();
        own.flat_map(move |strips| {
            self.particles.iter().filter(|particle| !particle.strip.is_empty()).map(move |particle| {
                let [thick, dyed] = [Module::StripWidth, Module::StripColor].map(|module| drawn(particle.seed, module));
                let width = if strips.wide_as_particles { self.width_of(particle, shape) } else { 1.0 };
                let outline =
                    Line { points: &self.points(particle, strips.in_world), corner_vertices: 0, cap_vertices: 0 }
                        .outline(camera, |along| width * amount(&strips.width_along, along, thick));
                let own = if strips.in_their_color { self.color_in_bytes(particle) } else { colors::WHITE };
                let over_life = self.color_of_strips.as_ref().map(|color| color.at(particle.life(), dyed));
                let along = colors::at_birth(&strips.color_along, 0.0, dyed);
                let color = [over_life.unwrap_or(colors::WHITE), along].into_iter().fold(own, colors::multiplied);
                Strip { outline, color: colors::in_shares(color) }
            })
        })
    }

    fn width_of(&self, particle: &Particle, shape: ParticleShape) -> f32 {
        let [x, y, z] = self.size(particle).to_array();
        let own = match (self.system.start_size.separate, shape) {
            (false, _) => x,
            (true, ParticleShape::Mesh) => (x * y * z).cbrt(),
            (true, _) => (x * y).sqrt(),
        };
        own * self.scale.element_product().abs().cbrt()
    }

    fn points(&self, particle: &Particle, left_in_world: bool) -> Vec<Vec3> {
        let there = self.placed();
        let place = |left: &Left| if left_in_world { left.at } else { there.transform_point3(left.at) };
        let head = there.transform_point3(particle.position);
        std::iter::once(head).chain(particle.strip.iter().rev().map(place)).collect()
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3};
    use sf_maps::draw::{Amount, ParticleShape, ParticleSystem, Strips, Tint};

    use super::super::Emitter;
    use super::super::tests::{AIR, rain};
    use crate::particles::Obstacles;
    use crate::view::View;

    fn falling(lifetime: f32) -> Emitter {
        let strips = Strips {
            share: 1.0,
            lifetime: Amount::Constant(lifetime),
            least_step: 0.0,
            in_world: false,
            wide_as_particles: true,
            long_as_particles: false,
            in_their_color: false,
            color_over_life: Tint::Color([1.0, 0.0, 0.5, 1.0]),
            width_along: Amount::Constant(0.5),
            color_along: Tint::Color([1.0; 4]),
        };
        let system = ParticleSystem { strips: Some(strips), per_second: Amount::Constant(1.0), ..rain() };
        let mut emitter = Emitter::new(system, Affine3A::IDENTITY, Vec3::ONE, AIR, 1);
        for _ in 0..90 {
            emitter.step(1.0 / 60.0, Vec3::ZERO, &Obstacles::default());
        }
        emitter
    }

    #[test]
    fn a_strip_reaches_back_as_long_as_its_share_of_the_life() {
        let long = |emitter: &Emitter| emitter.particles.iter().map(|particle| particle.strip.len()).max();
        let [short, whole] = [0.1, 1.0].map(|lifetime| long(&falling(lifetime)).expect("a drop"));
        assert!((12..=14).contains(&short) && whole > 25, "{short} {whole}");
    }

    #[test]
    fn a_strip_is_as_wide_as_its_curve_says_and_has_the_color_of_its_own() {
        let emitter = falling(0.1);
        let strips: Vec<_> = emitter.strips(ParticleShape::Billboard, &View::default().camera_matrices()).collect();
        assert_eq!(strips.len(), emitter.particles.len());
        let [first, second] = [strips[0].outline.corners[0], strips[0].outline.corners[1]];
        assert!((first.distance(second) - 0.5).abs() < 1e-3, "{first} {second}");
        assert_eq!(strips[0].color, [1.0, 0.0, 128.0 / 255.0, 1.0]);
    }
}
