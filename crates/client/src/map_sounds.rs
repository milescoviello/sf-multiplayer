use std::collections::HashMap;

use sf_maps::draw::{OneShots, Scene, Voice};
use sf_maps::sound::{Bus, SoundId};
use sf_maps::{NodeId, Part};
use sf_stage::{Level, Stage, fade_the_sound_of_lava};

use crate::audio_source::{AudioSource, Played};
use crate::chain_sounds::ChainSounds;
use crate::mixer::{Origin, Tone};
use crate::noises::{Hum, SoundOfAThing};
use crate::place::Placed;
use crate::{laser_audio_handler, random_pitch, sound_pan};

const OF_A_MAP: u64 = 1 << 61;
const HEARD_FOR_SECONDS: f32 = 6.0;

struct OnTheMap {
    voice: Voice,
    source: AudioSource,
    is_on: bool,
    one_shot_is_heard_for: f32,
    lava: Vec<usize>,
}

#[derive(Default)]
struct Sources {
    on_the_map: Vec<OnTheMap>,
    one_shots: Vec<OneShots>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OneShotOnTheMap {
    pub node: usize,
    pub clip: usize,
    pub volume: f32,
    pub pitch: Option<f32>,
}

#[derive(Default)]
pub struct MapSounds {
    map: u64,
    now: Sources,
    coming: Option<Sources>,
    nodes_in_the_file: Vec<NodeId>,
    nodes_in_the_match: HashMap<usize, usize>,
    waiting: Vec<OneShotOnTheMap>,
    played: Vec<SoundOfAThing>,
}

pub fn source_of(voice: &Voice) -> AudioSource {
    AudioSource::new(voice.sound.clone(), [voice.volume, voice.pitch, voice.pan])
}

pub fn hum_of(voice: &Voice, source: &AudioSource, origin: Origin) -> Hum {
    let tone = Tone { volume: source.volume(), cutoff: voice.cutoff, pitch: source.pitch, pan: source.pan_stereo };
    Hum { origin, sound: source.clip.clone(), loops: voice.loops, bus: voice.bus, tone }
}

pub fn taken_from(source: &mut AudioSource, bus: Bus, origin: Origin) -> Vec<SoundOfAThing> {
    let played = source.take_played().into_iter().filter_map(|played| match played {
        Played::OneShot(sound, volume) => Some(SoundOfAThing { origin, bus, sound, volume }),
        Played::Clip => None,
    });
    played.collect()
}

fn is_below(scene: &Scene, node: usize, above: usize) -> bool {
    std::iter::successors(Some(node), |node| scene.nodes[*node].parent).any(|node| node == above)
}

fn is_shown_on(level: &Level, node: usize) -> bool {
    let nodes = level.nodes_that_show(node);
    std::iter::successors(Some(node), |node| nodes[*node].parent.map(|parent| parent as usize))
        .all(|node| nodes[node].active)
}

fn lava_that_sets_the_volume(scene: &Scene, voice: usize) -> Vec<usize> {
    let flows = |node: &usize| scene.nodes[*node].scripts.iter().any(|script| &**script == "LavaFlow");
    let above = |node: usize| scene.nodes[node].parent;
    let is_of_its_pillar = |node: &usize| {
        let pillar = above(*node).and_then(above).and_then(above);
        pillar.is_some_and(|pillar| {
            let first = scene.voices.iter().find(|voice| is_below(scene, voice.node, pillar));
            first.is_some_and(|first| first.node == voice)
        })
    };
    (0..scene.nodes.len()).filter(flows).filter(is_of_its_pillar).collect()
}

impl Sources {
    fn of(scene: &Scene) -> Self {
        let placed = Placed::of(scene);
        let on_the_map = scene.voices.iter().map(|voice| {
            let mut source = source_of(voice);
            if voice.grows_with_speed.is_some() {
                ChainSounds::start(&mut source);
            }
            OnTheMap {
                voice: voice.clone(),
                source,
                is_on: placed.shown[voice.node],
                one_shot_is_heard_for: 0.0,
                lava: lava_that_sets_the_volume(scene, voice.node),
            }
        });
        Self { on_the_map: on_the_map.collect(), one_shots: scene.one_shots.clone() }
    }

    fn at(&mut self, node: usize) -> Option<&mut AudioSource> {
        self.on_the_map.iter_mut().find(|own| own.voice.node == node).map(|own| &mut own.source)
    }
}

impl MapSounds {
    pub fn enter(&mut self, scene: &Scene) {
        self.coming = Some(Sources::of(scene));
    }

    pub fn arrive(&mut self, nodes_in_the_file: &[NodeId], level: Option<&Level>) {
        let Some(coming) = self.coming.take() else { return };
        self.now = coming;
        self.map += 1;
        self.nodes_in_the_file = nodes_in_the_file.to_vec();
        let nodes = nodes_in_the_file.iter().enumerate();
        self.nodes_in_the_match = nodes.map(|(own, in_the_file)| (*in_the_file as usize, own)).collect();
        if let Some(level) = level {
            self.awake(level);
        }
        for one_shot in std::mem::take(&mut self.waiting) {
            self.play_one_shot(one_shot);
        }
    }

    fn awake(&mut self, level: &Level) {
        for ((node, place), drawn) in &level.drawn_when_awake {
            let is_a_pitch = matches!(level.tree.nodes[*node].parts.get(*place), Some(Part::RandomPitch { .. }));
            let in_the_file = self.nodes_in_the_file.get(*node).filter(|_| is_a_pitch);
            if let Some(source) = in_the_file.and_then(|node| self.now.at(*node as usize)) {
                random_pitch::awake(source, *drawn);
            }
        }
    }

    pub fn play(&mut self, one_shot: OneShotOnTheMap) {
        if self.coming.is_some() {
            self.waiting.push(one_shot);
        } else {
            self.play_one_shot(one_shot);
        }
    }

    fn play_one_shot(&mut self, OneShotOnTheMap { node, clip, volume, pitch }: OneShotOnTheMap) {
        let Some(node) = self.nodes_in_the_file.get(node).map(|node| *node as usize) else { return };
        let found = self.now.one_shots.iter().find(|own| own.node == node && own.clips.len() > clip);
        let Some((source, sound)) = found.map(|own| (own.source, own.clips[clip].clone())) else { return };
        self.sound_from(source, pitch, &sound, volume);
    }

    fn sound_from(&mut self, source: usize, pitch: Option<f32>, sound: &SoundId, volume: f32) {
        let on_the_map = self.now.on_the_map.iter_mut().enumerate();
        for (index, own) in on_the_map.filter(|(_, own)| own.voice.node == source) {
            own.source.pitch = pitch.unwrap_or(own.source.pitch);
            own.source.play_one_shot(sound.clone(), volume);
            own.one_shot_is_heard_for = HEARD_FOR_SECONDS;
            let origin = Origin::Thing(OF_A_MAP | self.map, index as u16);
            self.played.extend(taken_from(&mut own.source, own.voice.bus, origin));
        }
    }

    pub fn play_what_an_event_plays(&mut self, node: usize, clip: i64) {
        let Some(source) = self.nodes_in_the_file.get(node).map(|node| *node as usize) else { return };
        let clips = self.now.one_shots.iter().filter(|own| own.source == source).flat_map(|own| &own.clips);
        let Some(sound) = clips.into_iter().find(|sound| sound.path() == clip).cloned() else { return };
        self.sound_from(source, None, &sound, 1.0);
    }

    pub fn play_the_source_at(&mut self, node: usize) {
        let Some(source) = self.nodes_in_the_file.get(node).map(|node| *node as usize) else { return };
        let own = self.now.on_the_map.iter().find(|own| own.voice.node == source);
        if let Some(sound) = own.and_then(|own| own.voice.sound.clone()) {
            self.sound_from(source, None, &sound, 1.0);
        }
    }

    pub fn update(&mut self, level: Option<&Level>, stage: &Stage, seconds: f32) {
        for own in &mut self.now.on_the_map {
            own.one_shot_is_heard_for = (own.one_shot_is_heard_for - seconds).max(0.0);
        }
        let Some(level) = level else { return };
        for index in 0..self.now.on_the_map.len() {
            let Voice { node, grows_with_speed, pans_with_its_place, laser, .. } = self.now.on_the_map[index].voice;
            let Some(own) = self.nodes_in_the_match.get(&node).copied() else { continue };
            self.now.on_the_map[index].is_on = is_shown_on(level, own);
            let source = &mut self.now.on_the_map[index].source;
            if let Some(([multiplier, lerp_speed], body)) = grows_with_speed.zip(level.added.bodies[own]) {
                let velocity = stage.scene.bodies[body].velocity;
                ChainSounds { multiplier, lerp_speed }.update(source, velocity, seconds);
            }
            if pans_with_its_place {
                sound_pan::update(source, level.tree.nodes[own].position[2]);
            }
            let OnTheMap { source, lava, .. } = &mut self.now.on_the_map[index];
            for lava in lava.iter() {
                let look = self.nodes_in_the_match.get(lava).and_then(|lava| level.looks.get(lava));
                if let Some(wanted) = look.and_then(|look| look.fades_to_volume) {
                    source.set_volume(fade_the_sound_of_lava(source.volume(), wanted, seconds));
                }
            }
            if let Some(laser) = laser {
                self.update_a_laser(
                    index,
                    laser.hit,
                    self.nodes_in_the_match.get(&laser.ray).and_then(|ray| level.distance_to_hit(*ray)),
                    seconds,
                );
            }
        }
    }

    fn update_a_laser(&mut self, index: usize, hit: usize, distance_to_hit: Option<f32>, seconds: f32) {
        const LENGTH_OF_THE_RAY: f32 = 50.0;
        let distance_to_hit = distance_to_hit.unwrap_or(0.0);
        let hits = distance_to_hit > 0.0 && distance_to_hit < LENGTH_OF_THE_RAY;
        let Some(hit) = self.now.on_the_map.iter().position(|own| own.voice.node == hit) else { return };
        if let Ok([source, hit]) = self.now.on_the_map.get_disjoint_mut([index, hit]) {
            let sources = [&mut source.source, &mut hit.source];
            laser_audio_handler::update(sources, distance_to_hit, hits, seconds);
        }
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        self.now.on_the_map.iter().enumerate().filter(|(_, own)| own.is_on).filter_map(|(index, own)| {
            let hum = hum_of(&own.voice, &own.source, Origin::Thing(OF_A_MAP | self.map, index as u16));
            if own.voice.plays_at_once && own.voice.sound.is_some() {
                return Some(hum);
            }
            (own.one_shot_is_heard_for > 0.0).then_some(Hum { sound: None, ..hum })
        })
    }

    pub fn take_played(&mut self) -> Vec<SoundOfAThing> {
        std::mem::take(&mut self.played)
    }

    pub fn sounds(&self) -> Vec<SoundId> {
        let sources = self.coming.as_ref().unwrap_or(&self.now);
        let of_the_voices = sources.on_the_map.iter().filter_map(|own| own.voice.sound.clone());
        of_the_voices.chain(sources.one_shots.iter().flat_map(|own| own.clips.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use sf_maps::draw::{Node, OneShots, Scene, Voice};
    use sf_maps::sound::{Bus, SoundId};
    use sf_maps::{PhysicsSettings, Tree};
    use sf_stage::{Level, Luck, Stage};

    use super::{MapSounds, OneShotOnTheMap, lava_that_sets_the_volume};

    fn node(name: &str, parent: Option<usize>, scripts: &[&str]) -> Node {
        Node {
            name: name.into(),
            parent,
            active: true,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: scripts.iter().map(|script| Rc::from(*script)).collect(),
            layer: 0,
            mass: None,
        }
    }

    fn voice(node: usize, plays_at_once: bool) -> Voice {
        Voice {
            node,
            sound: plays_at_once.then(|| SoundId::new("hum", 1)),
            plays_at_once,
            loops: plays_at_once,
            volume: 0.7,
            cutoff: f32::INFINITY,
            pitch: 1.0,
            pitch_varies: [1.0; 2],
            pan: 0.0,
            bus: Bus::Effects,
            grows_with_speed: None,
            pans_with_its_place: false,
            laser: None,
        }
    }

    #[test]
    fn a_crate_is_heard_through_its_own_source_once_its_map_is_there() {
        let clips = vec![SoundId::new("low", 2), SoundId::new("high", 3)];
        let scene = Scene {
            nodes: vec![node("Map", None, &[]), node("Fan", Some(0), &[]), node("Crate", Some(0), &["ShakeOnImpact"])],
            voices: vec![voice(1, true), voice(2, false)],
            one_shots: vec![OneShots { node: 2, source: 2, at_the_start: false, clips: clips.clone() }],
            ..Scene::default()
        };
        let mut own = MapSounds::default();
        own.enter(&scene);
        let falls = OneShotOnTheMap { node: 1, clip: 1, volume: 0.5, pitch: None };
        own.play(falls);
        assert!(own.take_played().is_empty() && own.hums().next().is_none(), "the map is not there yet");
        own.arrive(&[0, 2, 1], None);
        let played = own.take_played();
        assert_eq!(
            played.iter().map(|one| (one.sound.clone(), one.volume)).collect::<Vec<_>>(),
            [(clips[1].clone(), 0.5)]
        );
        let hums: Vec<_> = own.hums().collect();
        assert_eq!(hums.iter().map(|hum| hum.sound.is_some()).collect::<Vec<_>>(), [true, false]);
        assert_eq!(hums[1].origin, played[0].origin);
        own.play(OneShotOnTheMap { clip: 7, ..falls });
        assert!(own.take_played().is_empty(), "it has no such sound");
        own.play_what_an_event_plays(1, 2);
        own.play_the_source_at(2);
        let played: Vec<_> = own.take_played().into_iter().map(|one| (one.sound, one.volume)).collect();
        assert_eq!(
            played,
            [(clips[0].clone(), 1.0), (SoundId::new("hum", 1), 1.0)],
            "what events call, a volume of its own"
        );
    }

    #[test]
    fn a_laser_hums_only_while_it_is_switched_on() {
        let mut blinks = node("Laser", Some(0), &[]);
        blinks.active = false;
        let scene =
            Scene { nodes: vec![node("Map", None, &[]), blinks], voices: vec![voice(1, true)], ..Scene::default() };
        let of_the_match = |own: &Node| sf_maps::Node {
            name: own.name.clone(),
            parent: own.parent.map(|parent| parent as u32),
            active: own.active,
            layer: 0,
            position: own.position,
            rotation: own.rotation,
            scale: own.scale,
            parts: vec![],
            file_orders: vec![],
        };
        let tree = Tree { name: "Map".into(), nodes: scene.nodes.iter().map(of_the_match).collect() };
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
        let mut own = MapSounds::default();
        own.enter(&scene);
        own.arrive(&[0, 1], None);
        let hums = [false, true, false].map(|is_on| {
            level.switch(&mut stage, 1, is_on);
            own.update(Some(&level), &stage, 0.02);
            own.hums().count()
        });
        assert_eq!(hums, [0, 1, 0]);
    }

    #[test]
    fn lava_sets_the_volume_of_the_sound_at_its_pillar() {
        let nodes = vec![
            node("Map", None, &[]),
            node("Lava_Pillar", Some(0), &[]),
            node("LavaEffect", Some(1), &[]),
            node("Mesh", Some(2), &["LavaFlow"]),
            node("PillarAudio", Some(1), &[]),
            node("Wind", Some(0), &[]),
        ];
        let scene = Scene { nodes, voices: vec![voice(4, true), voice(5, true)], ..Scene::default() };
        assert_eq!(lava_that_sets_the_volume(&scene, 4), [3]);
        assert_eq!(lava_that_sets_the_volume(&scene, 5), [0; 0]);
    }
}
