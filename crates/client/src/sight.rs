use fastrand::Rng;
use glam::Affine3A;
use sf_maps::draw::{OneShots, Particles, Scene, TrailLook, Voice};
use sf_maps::sound::SoundId;

use crate::figure::Outline;
use crate::mimic_rotation_particle::MimicRotationParticle;
use crate::mixer::{Origin, Tone};
use crate::noises::Hum;
use crate::particles::{Emitter, Obstacles};
use crate::place::Placed;
use crate::set_particle_color::{Character, SetParticleColor, Taken};
use crate::swarm::Swarm;
use crate::trail::Trail;

pub struct Sight {
    pub placed: Placed,
    pub parents: Vec<Option<usize>>,
    scene: Scene,
    first_spark: usize,
    trails: Vec<(usize, TrailLook)>,
    voices: Vec<Voice>,
    laughs: Vec<OneShots>,
}

pub struct Seen {
    swarm: Swarm,
    trails: Vec<Trail>,
    says: Vec<(SoundId, f32)>,
}

fn is_heard_at_once(scene: &Scene, voice: &Voice) -> bool {
    let laughs = |own: &OneShots| own.at_the_start && own.source == voice.node && !own.clips.is_empty();
    voice.plays_at_once && voice.sound.is_some() || scene.one_shots.iter().any(laughs)
}

impl Sight {
    pub fn new(scene: &Scene, first_spark: usize) -> Self {
        let placed = Placed::of(scene);
        Self {
            parents: scene.nodes.iter().map(|node| node.parent).collect(),
            trails: scene.trails.iter().filter(|(node, _)| placed.shown[*node]).cloned().collect(),
            scene: Scene { nodes: scene.nodes.clone(), particles: scene.particles.clone(), ..Scene::default() },
            voices: scene.voices.iter().filter(|voice| is_heard_at_once(scene, voice)).cloned().collect(),
            laughs: scene.one_shots.iter().filter(|own| own.at_the_start).cloned().collect(),
            first_spark,
            placed,
        }
    }

    pub fn is_under(&self, node: usize, above: usize) -> bool {
        std::iter::successors(Some(node), |node| self.parents[*node]).any(|node| node == above)
    }

    pub fn node_with(&self, script: &str) -> Option<usize> {
        (0..self.scene.nodes.len()).find(|node| self.runs(script, *node))
    }

    fn runs(&self, script: &str, node: usize) -> bool {
        self.scene.nodes[node].scripts.iter().any(|name| &**name == script)
    }

    pub fn is_made_by_others(&self, node: usize) -> bool {
        self.scene.particles.iter().flat_map(|own| &own.system.others).any(|other| other.node == node)
    }

    pub fn sparks(&self) -> usize {
        self.scene.particles.len()
    }

    pub fn begin(&self, world: &[Affine3A], gravity: f32, random: &mut Rng) -> Seen {
        let particles: Vec<&Particles> = self.scene.particles.iter().collect();
        let trails = self.trails.iter().map(|(node, look)| Trail::new(look.clone(), world[*node].translation.into()));
        let trails = trails.collect();
        let says = self.voices.iter().filter_map(|voice| {
            let [low, high] = voice.pitch_varies;
            let sound = match self.laughs.iter().find(|own| own.source == voice.node) {
                Some(laughs) => random.choice(&laughs.clips).cloned(),
                None => voice.sound.clone(),
            };
            Some((sound?, low + (high - low) * random.f32()))
        });
        let says = says.collect();
        Seen { trails, says, swarm: Swarm::new(&self.scene, &particles, world, [gravity, 0.0], || random.u32(..)) }
    }

    pub fn hums<'a>(
        &'a self,
        seen: &'a Seen,
        thing: u64,
        is_heard: impl Fn(usize) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, Hum)> + 'a {
        let voices = self.voices.iter().zip(&seen.says).enumerate();
        voices.filter(move |(_, (voice, _))| is_heard(voice.node)).map(move |(index, (voice, (sound, pitch)))| {
            let tone = Tone { volume: voice.volume, cutoff: voice.cutoff, pitch: voice.pitch * pitch, pan: voice.pan };
            let origin = Origin::Thing(thing, index as u16);
            (voice.node, Hum { origin, sound: Some(sound.clone()), loops: voice.loops, bus: voice.bus, tone })
        })
    }

    fn all<'a>(&'a self, seen: &'a Seen) -> impl Iterator<Item = (usize, &'a Emitter)> {
        self.scene.particles.iter().map(|own| own.node).zip(&seen.swarm.emitters)
    }

    pub fn emitters<'a>(
        &'a self,
        seen: &'a Seen,
        is_seen: impl Fn(usize) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, &'a Emitter)> {
        let sparks = self.all(seen).enumerate();
        let shown = sparks.filter(move |(_, (node, _))| is_seen(*node));
        shown.map(|(index, (_, emitter))| (self.first_spark + index, emitter))
    }

    pub fn ribbons<'a>(
        &'a self,
        seen: &'a Seen,
        is_seen: impl Fn(usize) -> bool + 'a,
    ) -> impl Iterator<Item = (Option<usize>, Outline)> + 'a {
        let trails = self.trails.iter().map(|(node, _)| *node).zip(&seen.trails);
        let shown = trails.filter(move |(node, _)| is_seen(*node));
        shown.filter_map(|(_, trail)| Some((Some(trail.material()?), trail.outline())))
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

    pub fn emitter(&mut self, sight: &Sight, node: usize) -> Option<&mut Emitter> {
        let own = sight.scene.particles.iter().position(|own| own.node == node)?;
        self.swarm.emitters.get_mut(own)
    }

    pub fn color(&mut self, sight: &Sight, color: [f32; 4]) {
        let root = || Character { my_material: None::<usize>, line: Some(color) };
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            if sight.runs("SetParticleColor", own.node)
                && let Some(Taken::StartColor(color)) = SetParticleColor::default().start(true, root())
            {
                emitter.set_color(color);
            }
        }
    }

    pub fn spray(&mut self, sight: &Sight, node: usize, at: Affine3A, particles: u32) {
        if let Some(emitter) = self.emitter(sight, node) {
            emitter.follow(at);
            emitter.spray(particles);
        }
    }

    pub fn switch(&mut self, sight: &Sight, world: &[Affine3A], is_on: &[bool]) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            emitter.follow(world[own.node]);
            emitter.switch(is_on[own.node]);
        }
    }

    pub fn collide(&mut self, obstacles: &Obstacles) {
        self.swarm.collide(obstacles);
    }

    pub fn step(&mut self, sight: &Sight, world: &[Affine3A], seconds: f32) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            emitter.follow(world[own.node]);
            if sight.runs("MimicRotationParticle", own.node) {
                let turn = emitter.turn();
                let turn = sf_physics::math::Quat { x: turn.x, y: turn.y, z: turn.z, w: turn.w };
                emitter.set_start_rotation_x(MimicRotationParticle::update(turn));
            }
        }
        self.swarm.step(seconds, 0.0);
        for ((node, _), trail) in sight.trails.iter().zip(&mut self.trails) {
            trail.step(seconds, world[*node].translation.into());
        }
    }
}
