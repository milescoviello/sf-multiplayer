use fastrand::Rng;
use glam::Affine3A;
use sf_maps::draw::{Particles, Scene, TrailLook};

use crate::figure::Outline;
use crate::particles::Emitter;
use crate::place::Placed;
use crate::swarm::Swarm;
use crate::trail::Trail;

pub struct Sight {
    pub placed: Placed,
    pub parents: Vec<Option<usize>>,
    scene: Scene,
    first_spark: usize,
    trails: Vec<(usize, TrailLook)>,
}

pub struct Seen {
    swarm: Swarm,
    trails: Vec<Trail>,
}

impl Sight {
    pub fn new(scene: &Scene, first_spark: usize) -> Self {
        let placed = Placed::of(scene);
        Self {
            parents: scene.nodes.iter().map(|node| node.parent).collect(),
            trails: scene.trails.iter().filter(|(node, _)| placed.shown[*node]).cloned().collect(),
            scene: Scene { nodes: scene.nodes.clone(), particles: scene.particles.clone(), ..Scene::default() },
            first_spark,
            placed,
        }
    }

    pub fn is_under(&self, node: usize, above: usize) -> bool {
        std::iter::successors(Some(node), |node| self.parents[*node]).any(|node| node == above)
    }

    pub fn begin(&self, world: &[Affine3A], gravity: f32, random: &mut Rng) -> Seen {
        let particles: Vec<&Particles> = self.scene.particles.iter().collect();
        let trails = self.trails.iter().map(|(node, look)| Trail::new(look.clone(), world[*node].translation.into()));
        Seen { trails: trails.collect(), swarm: Swarm::new(&self.scene, &particles, world, gravity, || random.u64(..)) }
    }

    fn sparks<'a>(&'a self, seen: &'a Seen) -> impl Iterator<Item = (usize, &'a Emitter)> {
        self.scene.particles.iter().map(|own| own.node).zip(&seen.swarm.emitters)
    }

    pub fn emitters<'a>(
        &'a self,
        seen: &'a Seen,
        is_seen: impl Fn(usize) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, &'a Emitter)> {
        let sparks = self.sparks(seen).enumerate();
        let shown = sparks.filter(move |(_, (node, _))| self.placed.shown[*node] && is_seen(*node));
        shown.map(|(index, (_, emitter))| (self.first_spark + index, emitter))
    }

    pub fn ribbons<'a>(
        &'a self,
        seen: &'a Seen,
        is_seen: impl Fn(usize) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, Outline)> + 'a {
        let trails = self.trails.iter().map(|(node, _)| *node).zip(&seen.trails);
        let shown = trails.filter(move |(node, _)| is_seen(*node));
        shown.filter_map(|(_, trail)| Some((trail.material()?, trail.outline())))
    }
}

impl Seen {
    pub fn play(&mut self, sight: &Sight, is_meant: impl Fn(usize) -> bool) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            if is_meant(own.node) {
                emitter.play();
            }
        }
    }

    pub fn spray(&mut self, sight: &Sight, node: usize, at: Affine3A, particles: u32) {
        let own = sight.scene.particles.iter().position(|own| own.node == node);
        if let Some(emitter) = own.map(|index| &mut self.swarm.emitters[index]) {
            emitter.follow(at);
            emitter.spray(particles);
        }
    }

    pub fn step(&mut self, sight: &Sight, world: &[Affine3A], seconds: f32) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            emitter.follow(world[own.node]);
        }
        self.swarm.step(seconds);
        for ((node, _), trail) in sight.trails.iter().zip(&mut self.trails) {
            trail.step(seconds, world[*node].translation.into());
        }
    }
}
