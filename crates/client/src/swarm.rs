use std::collections::HashMap;

use glam::{Affine3A, Quat, Vec3};
use sf_maps::draw::{Moment, Offspring, Particles, Scene, WindZone};

use crate::particles::{Emitter, Obstacles};

struct Link {
    from: usize,
    to: usize,
    how: Offspring,
}

#[derive(Default)]
pub struct Swarm {
    pub emitters: Vec<Emitter>,
    turned: HashMap<usize, Quat>,
    links: Vec<Link>,
    places: Vec<Affine3A>,
    winds: Vec<(Vec3, WindZone)>,
    slid: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprinkle {
    pub turned: Option<Quat>,
    pub start_speed: f32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Sprinkle(Sprinkle),
    Play,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cued {
    pub node: usize,
    pub cue: Cue,
}

fn turned(place: Affine3A, turn: Quat) -> Affine3A {
    let (scale, _, at) = place.to_scale_rotation_translation();
    Affine3A::from_scale_rotation_translation(scale, turn, at)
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
        let blows = |node: usize| world[node].transform_vector3(Vec3::Z);
        let winds = scene.wind_zones.iter().map(|(node, wind)| (blows(*node), *wind)).collect();
        Self {
            emitters,
            turned: HashMap::new(),
            links,
            places: particles.iter().map(|own| world[own.node]).collect(),
            slid: Vec3::ZERO,
            winds,
        }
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
        self.slid = by;
        (0..self.places.len()).for_each(|emitter| self.put(emitter));
    }

    fn put(&mut self, emitter: usize) {
        let place = self.places[emitter];
        let place = self.turned.get(&emitter).map_or(place, |turn| turned(place, *turn));
        self.emitters[emitter].follow(Affine3A::from_translation(self.slid) * place);
    }

    pub fn sprinkle(&mut self, emitter: usize, Sprinkle { turned: turn, start_speed, count }: &Sprinkle) {
        self.turned.extend(turn.map(|turn| (emitter, turn)));
        self.put(emitter);
        let own = &mut self.emitters[emitter];
        own.set_top_speed(*start_speed);
        own.spray(*count);
    }

    pub fn collide(&mut self, obstacles: &Obstacles) {
        self.emitters.iter_mut().for_each(|emitter| emitter.collide(obstacles));
    }

    pub fn step(&mut self, seconds: f32, time: f32) {
        let wind = self.winds.iter().map(|(toward, wind)| *toward * wind.strength(time)).sum();
        for emitter in &mut self.emitters {
            emitter.step(seconds, wind);
        }
        for Link { from, to, how } in self.links.iter().filter(|link| link.how.at == Moment::Birth) {
            if let Ok([parent, child]) = self.emitters.get_disjoint_mut([*from, *to]) {
                parent.give_birth(child, how);
            }
        }
    }
}
