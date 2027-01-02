use fastrand::Rng;
use glam::Affine3A;
use sf_maps::draw::{OneShots, Particles, Scene, TrailLook, Voice};
use sf_maps::sound::SoundId;

use crate::line::Stroke;
use crate::map_sounds::OneShotOnTheMap;
use crate::mimic_rotation_particle::MimicRotationParticle;
use crate::mixer::{Origin, Tone};
use crate::noises::Hum;
use crate::particles::{Carrier, Emitter, Obstacles};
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
    speakers: Vec<Voice>,
    one_shots: Vec<OneShots>,
}

pub struct Seen {
    swarm: Swarm,
    trails: Vec<Trail>,
    says: Vec<(SoundId, f32)>,
    called: Vec<(usize, Hum)>,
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
            speakers: scene.voices.clone(),
            one_shots: scene.one_shots.clone(),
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

    pub fn runs(&self, script: &str, node: usize) -> bool {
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
        let trails = self.trails.iter().map(|(_, look)| Trail::new(look.clone()));
        let trails = trails.collect();
        let says = self.voices.iter().filter_map(|voice| {
            let [low, high] = voice.pitch_varies;
            let is_heard = |own: &&OneShots| own.at_the_start && own.source == voice.node;
            let sound = match self.one_shots.iter().find(is_heard) {
                Some(laughs) => random.choice(&laughs.clips).cloned(),
                None => voice.sound.clone(),
            };
            Some((sound?, low + (high - low) * random.f32()))
        });
        let says = says.collect();
        let called = vec![];
        Seen {
            trails,
            says,
            called,
            swarm: Swarm::new(&self.scene, &particles, world, [gravity, 0.0], || random.u32(..)),
        }
    }

    pub fn hums<'a>(
        &'a self,
        seen: &'a Seen,
        thing: u64,
        is_heard: impl Fn(usize) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, Hum)> + 'a {
        let voices = self.voices.iter().zip(&seen.says).enumerate();
        let voices = voices.map(move |(index, (voice, (sound, pitch)))| {
            let tone = Tone { volume: voice.volume, cutoff: voice.cutoff, pitch: voice.pitch * pitch, pan: voice.pan };
            let origin = Origin::Thing(thing, index as u16);
            (voice.node, Hum { origin, sound: Some(sound.clone()), loops: voice.loops, bus: voice.bus, tone })
        });
        voices.chain(seen.called.iter().cloned()).filter(move |(node, _)| is_heard(*node))
    }

    fn call(&self, seen: &mut Seen, thing: u64, node: usize, change: impl FnOnce(&Voice, &mut Hum)) {
        let Some(voice) = self.speakers.iter().find(|voice| voice.node == node) else { return };
        let origin = Origin::Thing(thing, (self.voices.len() + seen.called.len()) as u16);
        let tone = Tone { volume: voice.volume, cutoff: voice.cutoff, pitch: voice.pitch, pan: voice.pan };
        let mut hum = Hum { origin, sound: None, loops: false, bus: voice.bus, tone };
        change(voice, &mut hum);
        seen.called.push((node, hum));
    }

    pub fn play_the_sound_at(&self, seen: &mut Seen, thing: u64, node: usize) {
        self.call(seen, thing, node, |voice, hum| (hum.sound, hum.loops) = (voice.sound.clone(), voice.loops));
    }

    pub fn play_the_sound_of_an_event(&self, seen: &mut Seen, thing: u64, node: usize, clip: i64) {
        let clips = self.one_shots.iter().filter(|own| own.source == node).flat_map(|own| &own.clips);
        let sound = clips.into_iter().find(|sound| sound.path() == clip).cloned();
        self.call(seen, thing, node, |_, hum| hum.sound = sound);
    }

    pub fn play_one_shot(&self, seen: &mut Seen, thing: u64, what: OneShotOnTheMap) {
        let OneShotOnTheMap { node, clip, volume, pitch } = what;
        let meant = self.one_shots.iter().find(|own| own.node == node && own.clips.len() > clip);
        let Some((own, sound)) = meant.map(|own| (own, &own.clips[clip])) else { return };
        if own.at_the_start && seen.say(self, own.source, sound) {
            return;
        }
        self.call(seen, thing, own.source, |_, hum| {
            hum.sound = Some(sound.clone());
            hum.tone.volume *= volume;
            hum.tone.pitch = pitch.unwrap_or(hum.tone.pitch);
        });
    }

    pub fn start_with(&self, seen: &mut Seen, clip: usize) {
        if let Some((own, sound)) =
            self.one_shots.iter().find(|own| own.at_the_start).and_then(|own| Some((own, own.clips.get(clip)?)))
        {
            seen.say(self, own.source, sound);
        }
    }

    pub fn play_a_late_clip(&self, seen: &mut Seen, thing: u64, clip: usize) {
        let late = self.one_shots.iter().find(|own| !own.at_the_start && own.clips.len() > clip);
        if let Some(own) = late {
            self.call(seen, thing, own.source, |_, hum| hum.sound = Some(own.clips[clip].clone()));
        }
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
    ) -> impl Iterator<Item = Stroke<'a>> + 'a {
        let trails = self.trails.iter().map(|(node, _)| *node).zip(&seen.trails);
        let shown = trails.filter(move |(node, _)| is_seen(*node));
        shown.filter_map(|(_, trail)| trail.stroke())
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

    pub fn stop_emitting(&mut self, sight: &Sight, is_meant: impl Fn(usize) -> bool) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            if is_meant(own.node) {
                emitter.stop_emitting();
            }
        }
    }

    pub fn stop(&mut self, sight: &Sight, is_meant: impl Fn(usize) -> bool) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            if is_meant(own.node) {
                emitter.stop_emitting();
            }
        }
    }

    fn say(&mut self, sight: &Sight, node: usize, sound: &SoundId) -> bool {
        let said = sight.voices.iter().position(|voice| voice.node == node).and_then(|own| self.says.get_mut(own));
        said.map(|(said, _)| said.clone_from(sound)).is_some()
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

    pub fn hang_on(&mut self, sight: &Sight, bodies: &[usize], carrier: impl Fn(usize) -> Option<Carrier>) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            let mut above = std::iter::successors(Some(own.node), |node| sight.parents[*node]);
            let body = above.find_map(|node| bodies.iter().position(|body| *body == node));
            emitter.hang_on(body.and_then(&carrier));
        }
    }

    pub fn follow(&mut self, sight: &Sight, world: &[Affine3A]) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            emitter.follow(world[own.node]);
        }
    }

    pub fn step(&mut self, sight: &Sight, world: &[Affine3A], seconds: f32, obstacles: &Obstacles) {
        for (own, emitter) in sight.scene.particles.iter().zip(&mut self.swarm.emitters) {
            emitter.follow(world[own.node]);
            if sight.runs("MimicRotationParticle", own.node) {
                let turn = emitter.turn();
                let turn = sf_physics::math::Quat { x: turn.x, y: turn.y, z: turn.z, w: turn.w };
                emitter.set_start_rotation_x(MimicRotationParticle::update(turn));
            }
        }
        self.swarm.step(seconds, 0.0, obstacles);
    }

    pub fn lengthen_the_trails(&mut self, sight: &Sight, world: &[Affine3A], now: f32) {
        for ((node, _), trail) in sight.trails.iter().zip(&mut self.trails) {
            trail.add_point(world[*node].translation.into(), now);
        }
    }
}
