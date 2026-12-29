use std::collections::HashMap;

use fastrand::Rng;
use glam::{Affine3A, Vec3};
use sf_maps::draw::{Scene, Voice};
use sf_maps::sound::SoundId;
use sf_stage::Look;

use crate::mixer::{Origin, Tone};
use crate::noises::Hum;
use crate::place::Placed;

const OF_A_MAP: u64 = 1 << 61;
const OF_THE_FIRE: u64 = 1 << 60;

struct Hummer {
    voice: Voice,
    sound: SoundId,
    volume: f32,
    target: Option<f32>,
    at: Vec3,
    moved: f32,
}

#[derive(Default)]
pub struct MapHums {
    map: u64,
    hummers: Vec<Hummer>,
    coming: Option<Vec<Hummer>>,
    lava: HashMap<usize, Vec<usize>>,
    since_measured: f32,
}

pub struct Fire {
    voice: Voice,
    volume: f32,
    burns_for: f32,
}

fn eased(now: f32, wanted: f32, share: f32) -> f32 {
    now + (wanted - now) * share.clamp(0.0, 1.0)
}

fn below(scene: &Scene, node: usize, ancestor: usize) -> bool {
    std::iter::successors(Some(node), |node| scene.nodes[*node].parent).any(|node| node == ancestor)
}

fn lava_voices(scene: &Scene) -> HashMap<usize, Vec<usize>> {
    let mut found = HashMap::new();
    for (node, raw) in scene.nodes.iter().enumerate() {
        if !raw.scripts.iter().any(|script| &**script == "LavaFlow") {
            continue;
        }
        let Some(pillar) =
            raw.parent.and_then(|parent| scene.nodes[parent].parent).and_then(|parent| scene.nodes[parent].parent)
        else {
            continue;
        };
        if let Some(voice) = scene.voices.iter().find(|voice| below(scene, voice.node, pillar)) {
            found.entry(voice.node).or_insert_with(Vec::new).push(node);
        }
    }
    found
}

impl MapHums {
    pub fn enter(&mut self, scene: &Scene) {
        let placed = Placed::of(scene);
        let mut random = Rng::new();
        let heard = scene.voices.iter().filter(|voice| placed.shown[voice.node]);
        let hummer = |voice: &Voice| Hummer {
            sound: voice.sounds[random.usize(..voice.sounds.len())].clone(),
            volume: if voice.grows_with_speed.is_some() { 0.0 } else { voice.volume },
            target: None,
            at: placed.world[voice.node].translation.into(),
            moved: 0.0,
            voice: voice.clone(),
        };
        self.lava = lava_voices(scene);
        self.coming = Some(heard.map(hummer).collect());
    }

    pub fn arrive(&mut self) {
        if let Some(coming) = self.coming.take() {
            self.hummers = coming;
            self.map += 1;
        }
    }

    pub fn set_looks(&mut self, looks: &HashMap<usize, Look>) {
        let lava = &self.lava;
        for hummer in self.coming.as_mut().unwrap_or(&mut self.hummers) {
            let Some(nodes) = lava.get(&hummer.voice.node) else { continue };
            hummer.target =
                nodes.iter().filter_map(|node| looks.get(node).and_then(|look| look.fades_to_volume)).next_back();
        }
    }

    pub fn follow(&mut self, world: &[Affine3A]) {
        for hummer in self.coming.as_mut().unwrap_or(&mut self.hummers) {
            let at = Vec3::from(world[hummer.voice.node].translation);
            hummer.moved += at.distance(hummer.at);
            hummer.at = at;
        }
    }

    pub fn step(&mut self, seconds: f32) {
        const MEASURED_OVER: f32 = 0.1;
        for hummer in &mut self.hummers {
            if let Some(wanted) = hummer.target {
                hummer.volume = eased(hummer.volume, wanted, seconds * 3.0);
            }
        }
        self.since_measured += seconds;
        if self.since_measured < MEASURED_OVER {
            return;
        }
        for hummer in &mut self.hummers {
            let Some([multiplier, easing]) = hummer.voice.grows_with_speed else { continue };
            let wanted = (hummer.moved / self.since_measured).powf(1.5) * 0.01 * multiplier;
            let share = if easing == 0.0 { 1.0 } else { easing * self.since_measured };
            hummer.volume = eased(hummer.volume, wanted, share);
            hummer.moved = 0.0;
        }
        self.since_measured = 0.0;
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        self.hummers.iter().enumerate().map(|(index, hummer)| {
            let Voice { pitch, pan, loops, bus, cutoff, .. } = hummer.voice;
            let tone = Tone { volume: hummer.volume.min(1.0), cutoff, pitch, pan };
            Hum {
                origin: Origin::Thing(OF_A_MAP | self.map, index as u16),
                sound: hummer.sound.clone(),
                loops,
                bus,
                tone,
            }
        })
    }
}

impl Fire {
    pub fn new(voice: Voice) -> Self {
        Self { voice, volume: 0.0, burns_for: 0.0 }
    }

    pub fn feed(&mut self) {
        const SECONDS: f32 = 3.0;
        self.burns_for = SECONDS;
    }

    pub fn step(&mut self, seconds: f32) {
        const EASES_PER_SECOND: f32 = 30.0;
        self.burns_for -= seconds;
        let wanted = if self.burns_for > 0.0 { 1.0 } else { 0.0 };
        self.volume = eased(self.volume, wanted, seconds * EASES_PER_SECOND);
    }

    pub fn hum(&self) -> Hum {
        let Voice { pitch, pan, loops, bus, cutoff, ref sounds, .. } = self.voice;
        let tone = Tone { volume: self.volume, cutoff, pitch, pan };
        Hum { origin: Origin::Thing(OF_THE_FIRE, 0), sound: sounds[0].clone(), loops, bus, tone }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::rc::Rc;

    use glam::{Affine3A, Vec3};
    use sf_maps::draw::{Node, Scene, Voice};
    use sf_maps::sound::{Bus, SoundId};
    use sf_stage::Look;

    use super::{Fire, MapHums};

    fn voice(grows_with_speed: Option<[f32; 2]>) -> Voice {
        let sounds = vec![SoundId::default()];
        let (volume, pitch, pitch_varies, pan, bus) = (0.7, 1.0, [1.0; 2], 0.0, Bus::Effects);
        Voice {
            node: 0,
            sounds,
            loops: true,
            volume,
            cutoff: f32::INFINITY,
            pitch,
            pitch_varies,
            pan,
            bus,
            grows_with_speed,
        }
    }

    fn volumes(hums: &MapHums) -> Vec<f32> {
        hums.hums().map(|hum| hum.tone.volume).collect()
    }

    #[test]
    fn a_chain_is_loud_while_it_moves_and_starts_with_its_map() {
        let node = Node {
            name: "Chain".into(),
            parent: None,
            active: true,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: vec![],
            network_index: None,
            weapon: None,
            layer: 0,
            mass: None,
            colliders: vec![],
        };
        let voices = vec![voice(None), voice(Some([2.0, 0.0]))];
        let mut hums = MapHums::default();
        hums.enter(&Scene { nodes: vec![node], voices, ..Scene::default() });
        assert_eq!(volumes(&hums), [0.0; 0]);
        hums.arrive();
        assert_eq!(volumes(&hums), [0.7, 0.0]);
        hums.follow(&[Affine3A::from_translation(Vec3::Y * 0.4)]);
        hums.step(0.1);
        assert!((volumes(&hums)[1] - 0.16).abs() < 1e-5, "{:?}", volumes(&hums));
        hums.step(0.1);
        assert_eq!(volumes(&hums), [0.7, 0.0]);
    }

    #[test]
    fn lava_volume_follows_its_pillar_audio() {
        let node = |name: &str, parent: Option<usize>, scripts: &[&str]| Node {
            name: name.into(),
            parent,
            active: true,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: scripts.iter().map(|script| Rc::from(*script)).collect(),
            network_index: None,
            weapon: None,
            layer: 0,
            mass: None,
            colliders: vec![],
        };
        let nodes = vec![
            node("Map", None, &[]),
            node("Lava_Pillar", Some(0), &[]),
            node("LavaEffect", Some(1), &[]),
            node("Mesh", Some(2), &["LavaFlow"]),
            node("PillarAudio", Some(1), &[]),
        ];
        let mut audio = voice(None);
        audio.node = 4;
        audio.volume = 0.0;
        let mut hums = MapHums::default();
        hums.enter(&Scene { nodes, voices: vec![audio], ..Scene::default() });
        hums.arrive();
        let looks = HashMap::from([(3, Look { fades_to_volume: Some(0.5), ..Look::default() })]);
        hums.set_looks(&looks);
        hums.step(0.1);
        assert!((volumes(&hums)[0] - 0.15).abs() < 1e-6);
        let looks = HashMap::from([(3, Look { fades_to_volume: Some(0.0), ..Look::default() })]);
        hums.set_looks(&looks);
        hums.step(0.1);
        assert!((volumes(&hums)[0] - 0.105).abs() < 1e-6);
    }

    #[test]
    fn a_fire_is_heard_for_three_seconds() {
        let mut fire = Fire::new(voice(None));
        fire.feed();
        fire.step(0.1);
        assert_eq!(fire.hum().tone.volume, 1.0);
        fire.step(3.0);
        assert_eq!(fire.hum().tone.volume, 0.0);
    }
}
