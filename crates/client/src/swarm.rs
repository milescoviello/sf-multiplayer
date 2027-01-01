use std::collections::{HashMap, HashSet};

use glam::{Affine3A, Quat, Vec3};
use sf_maps::draw::{Offspring, Particles, Scene, WindZone};

use crate::particles::{Air, Emitter, Obstacles};

struct Link {
    from: usize,
    to: usize,
    brood: usize,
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
    stand_ins: HashSet<usize>,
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

fn blown(winds: &[(Vec3, WindZone)], time: f32) -> Vec3 {
    winds.iter().map(|(toward, wind)| *toward * wind.strength(time)).sum()
}

impl Swarm {
    pub fn new(
        scene: &Scene,
        particles: &[&Particles],
        world: &[Affine3A],
        [gravity, time]: [f32; 2],
        mut seed: impl FnMut() -> u32,
    ) -> Self {
        let blows = |node: usize| world[node].transform_vector3(Vec3::Z);
        let winds: Vec<_> = scene.wind_zones.iter().map(|(node, wind)| (blows(*node), *wind)).collect();
        let air = Air { gravity, wind: blown(&winds, time) };
        let emitter = |own: &&Particles| {
            let scale = scene.nodes[own.node].scale.into();
            Emitter::new(own.system.clone(), world[own.node], scale, air, seed())
        };
        let mut emitters: Vec<Emitter> = particles.iter().map(emitter).collect();
        let place = |node: usize| particles.iter().position(|own| own.node == node);
        let mut links = Vec::new();
        for (from, own) in particles.iter().enumerate() {
            for (brood, how) in own.system.others.iter().enumerate() {
                let Some(to) = place(how.node) else { continue };
                if let Ok([parent, child]) = emitters.get_disjoint_mut([from, to]) {
                    parent.raise(brood, child);
                    links.push(Link { from, to, brood, how: *how });
                }
            }
        }
        Self {
            emitters,
            turned: HashMap::new(),
            links,
            places: particles.iter().map(|own| world[own.node]).collect(),
            slid: Vec3::ZERO,
            stand_ins: HashSet::new(),
            winds,
        }
    }

    pub fn switch(&mut self, nodes: &[usize], shown: &[bool]) {
        for (emitter, node) in self.emitters.iter_mut().zip(nodes) {
            emitter.switch(shown[*node]);
        }
    }

    /// The game copies what hangs on joints while a map slides, and the particles of the copy and of the one that comes
    /// back begin anew.
    pub fn let_a_stand_in_show(&mut self, emitter: usize, shows: bool) {
        let has_changed = if shows { self.stand_ins.insert(emitter) } else { self.stand_ins.remove(&emitter) };
        if has_changed {
            self.emitters[emitter].switch(false);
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
        let wind = blown(&self.winds, time);
        let (children, parents): (Vec<_>, Vec<_>) =
            (0..self.emitters.len()).partition(|own| self.links.iter().any(|link| link.to == *own));
        for own in parents {
            self.emitters[own].step(seconds, wind);
        }
        for Link { from, to, brood, how } in &self.links {
            for conceived in self.emitters[*from].conceived(*brood) {
                self.emitters[*to].give_birth(&conceived, how);
            }
        }
        for own in children {
            self.emitters[own].step(seconds, wind);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Affine3A;
    use sf_maps::draw::{Amount, Node, ParticleLook, ParticleShape, ParticleSystem, Particles, Scene};

    use super::Swarm;
    use crate::particles::tests::rain;

    #[test]
    fn the_sparks_of_a_stand_in_and_of_what_comes_back_begin_anew() {
        let look = ParticleLook {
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
        };
        let node = Node {
            name: String::new(),
            parent: None,
            active: true,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: vec![],
            layer: 0,
            mass: None,
        };
        let system = ParticleSystem { per_second: Amount::Constant(120.0), ..rain() };
        let own = Particles { node: 0, system, look };
        let scene = Scene { nodes: vec![node], ..Scene::default() };
        let mut swarm = Swarm::new(&scene, &[&own], &[Affine3A::IDENTITY], [0.0; 2], || 7);
        let mut living_after = |shows: bool, frames: usize| {
            for _ in 0..frames {
                swarm.let_a_stand_in_show(0, shows);
                swarm.switch(&[0], &[true]);
                swarm.step(1.0 / 60.0, 0.0);
            }
            swarm.emitters[0].particles.len()
        };
        let first = living_after(false, 1);
        assert!(living_after(false, 9) > first + 15);
        assert_eq!(living_after(true, 1), first);
        assert!(living_after(true, 9) > first + 15);
        assert_eq!(living_after(false, 1), first);
    }
}
