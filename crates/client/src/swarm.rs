use glam::{Affine3A, Vec3};
use sf_maps::draw::{Moment, Offspring, Particles, Scene};

use crate::particles::Emitter;

struct Link {
    from: usize,
    to: usize,
    how: Offspring,
}

#[derive(Default)]
pub struct Swarm {
    pub emitters: Vec<Emitter>,
    links: Vec<Link>,
    places: Vec<Affine3A>,
}

impl Swarm {
    pub fn new(
        scene: &Scene,
        particles: &[&Particles],
        world: &[Affine3A],
        gravity: f32,
        mut seed: impl FnMut() -> u64,
    ) -> Self {
        let emitter = |own: &&Particles| {
            let scale = scene.nodes[own.node].scale.into();
            Emitter::new(own.system.clone(), world[own.node], scale, gravity, seed())
        };
        let mut emitters: Vec<Emitter> = particles.iter().map(emitter).collect();
        let place = |node: usize| particles.iter().position(|own| own.node == node);
        let mut links = Vec::new();
        for (from, own) in particles.iter().enumerate() {
            for how in &own.system.others {
                links.extend(place(how.node).map(|to| Link { from, to, how: *how }));
            }
        }
        for link in &links {
            emitters[link.to].leave_births_to_another();
        }
        Self { emitters, links, places: particles.iter().map(|own| world[own.node]).collect() }
    }

    pub fn switch(&mut self, nodes: &[usize], shown: &[bool]) {
        for (emitter, node) in self.emitters.iter_mut().zip(nodes) {
            emitter.switch(shown[*node]);
        }
    }

    pub fn place(&mut self, nodes: &[usize], world: &[Affine3A], slid: Vec3) {
        self.places = nodes.iter().map(|node| world[*node]).collect();
        self.slide(slid);
    }

    pub fn slide(&mut self, by: Vec3) {
        for (emitter, place) in self.emitters.iter_mut().zip(&self.places) {
            emitter.follow(Affine3A::from_translation(by) * *place);
        }
    }

    pub fn step(&mut self, seconds: f32) {
        for emitter in &mut self.emitters {
            emitter.step(seconds);
        }
        for Link { from, to, how } in self.links.iter().filter(|link| link.how.at == Moment::Birth) {
            if let Ok([parent, child]) = self.emitters.get_disjoint_mut([*from, *to]) {
                parent.give_birth(child, how);
            }
        }
    }
}
