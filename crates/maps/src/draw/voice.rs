use super::Art;
use super::screen::{calls, record};
use crate::extract::MAIN_SCENE;
use crate::extract::hierarchy::{Component, Hierarchy, RawNode};
use crate::extract::scripts;
use crate::extract::start_scene::{list, pointers, reference};
use crate::managed::{Record, Value};
use crate::sound::{Bus, SoundId};
use crate::unity::{Pointer, Reader, Result, fail};

pub(crate) const AUDIO_SOURCE: i32 = 82;
const AUDIO_LOW_PASS_FILTER: i32 = 169;

#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub node: usize,
    pub sound: Option<SoundId>,
    pub plays_at_once: bool,
    pub loops: bool,
    pub volume: f32,
    pub cutoff: f32,
    pub pitch: f32,
    pub pitch_varies: [f32; 2],
    pub pan: f32,
    pub bus: Bus,
    pub grows_with_speed: Option<[f32; 2]>,
    pub pans_with_its_place: bool,
    pub laser: Option<Laser>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Laser {
    pub ray: usize,
    pub hit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OneShots {
    pub node: usize,
    pub source: usize,
    pub at_the_start: bool,
    pub clips: Vec<SoundId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Songs {
    pub of_the_map: Option<SoundId>,
    pub of_the_boss_weapon: Option<SoundId>,
    pub when_it_is_gone: Option<SoundId>,
}

pub(crate) struct AudioSource {
    pub enabled: bool,
    pub sound: Option<Pointer>,
    pub bus: Bus,
    pub plays_at_once: bool,
    pub volume: f32,
    pub cutoff: f32,
    pub pitch: f32,
    pub loops: bool,
    pub pan: f32,
}

fn low_pass_cutoff(raw: &RawNode) -> Result<f32> {
    let Some(filter) = raw.components.iter().find(|part| part.class == AUDIO_LOW_PASS_FILTER) else {
        return Ok(f32::INFINITY);
    };
    let mut data = filter.at.read()?;
    data.pointer()?;
    let enabled = data.script_bool()?;
    let _resonance = data.f32()?;
    let curve = scripts::curve(&mut data)?;
    data.finish()?;
    if !enabled {
        return Ok(f32::INFINITY);
    }
    let Some(key) = curve.keys.first() else { return fail("audio filter without a cutoff curve") };
    Ok(key.value * 22000.0)
}

impl AudioSource {
    pub(crate) fn of(files: &crate::unity::GameFiles, raw: &RawNode) -> Result<Option<Self>> {
        let Some(source) = raw.components.iter().find(|part| part.class == AUDIO_SOURCE) else { return Ok(None) };
        let mut data = source.at.read()?;
        data.pointer()?;
        let enabled = data.script_bool()?;
        let group = files.follow(&source.at, data.pointer()?)?;
        let sound = files.follow(&source.at, data.pointer()?)?;
        let plays_at_once = data.script_bool()?;
        let [volume, pitch] = data.floats()?;
        let [loops, is_mute, _, _] = [data.flag()?, data.flag()?, data.flag()?, data.flag()?];
        data.i32()?;
        let [_, _, _, pan] = data.floats()?;
        let bus = group.map(|group| Bus::of(&group.read().and_then(|mut group| Reader::string(&mut group))?));
        let cutoff = low_pass_cutoff(raw)?;
        Ok(Some(Self {
            enabled: enabled && !is_mute,
            sound,
            bus: bus.transpose()?.unwrap_or_default(),
            plays_at_once,
            volume,
            cutoff,
            pitch,
            loops,
            pan,
        }))
    }
}

impl Voice {
    pub fn at_new_places(&self, new: impl Fn(usize) -> Option<usize>) -> Option<Self> {
        let laser = self.laser.and_then(|Laser { ray, hit }| Some(Laser { ray: new(ray)?, hit: new(hit)? }));
        Some(Self { node: new(self.node)?, laser, ..self.clone() })
    }
}

impl OneShots {
    pub fn at_new_places(&self, new: impl Fn(usize) -> Option<usize>) -> Option<Self> {
        Some(Self { node: new(self.node)?, source: new(self.source)?, ..self.clone() })
    }
}

fn script<'a>(raw: &'a RawNode, name: &str) -> Option<&'a Component> {
    raw.components.iter().find(|part| part.script.as_deref() == Some(name))
}

fn ray_below(hierarchy: &Hierarchy, node: usize) -> Option<usize> {
    let raw = &hierarchy.nodes[node];
    if script(raw, "RayCast").is_some() {
        return Some(node);
    }
    raw.children.iter().find_map(|below| ray_below(hierarchy, *below))
}

impl Art {
    pub(super) fn voice(&self, hierarchy: &Hierarchy, node: usize) -> Result<Option<Voice>> {
        let raw = &hierarchy.nodes[node];
        let Some(source) = AudioSource::of(&self.files, raw)?.filter(|source| source.enabled) else { return Ok(None) };
        let numbers = |name: &str, [one, other]: [&str; 2]| -> Result<Option<[f32; 2]>> {
            let Some(own) = script(raw, name) else { return Ok(None) };
            let settings = self.settings.read(&self.files, &own.at)?.values;
            Ok(Some([settings.number(one)?, settings.number(other)?]))
        };
        let AudioSource { volume, cutoff, pitch, pan, bus, loops, plays_at_once, .. } = source;
        Ok(Some(Voice {
            node,
            sound: source.sound.as_ref().map(SoundId::of),
            plays_at_once,
            loops,
            volume,
            cutoff,
            pitch,
            pitch_varies: numbers("RandomPitch", ["min", "max"])?.unwrap_or([1.0; 2]),
            pan,
            bus,
            grows_with_speed: numbers("ChainSounds", ["multiplier", "lerpSpeed"])?,
            pans_with_its_place: script(raw, "SoundPan").is_some(),
            laser: self.laser(hierarchy, node)?,
        }))
    }

    fn laser(&self, hierarchy: &Hierarchy, node: usize) -> Result<Option<Laser>> {
        let Some(own) = script(&hierarchy.nodes[node], "LaserAudioHandler") else { return Ok(None) };
        let settings = self.settings.read(&self.files, &own.at)?.values;
        let hit = hierarchy.owner(&self.files, &own.at, reference(&settings, "hitSource")?)?;
        Ok(ray_below(hierarchy, node).zip(hit).map(|(ray, hit)| Laser { ray, hit }))
    }

    pub(super) fn one_shots(&self, hierarchy: &Hierarchy, node: usize) -> Result<Vec<OneShots>> {
        const SCRIPTS: [(&str, &str); 4] = [
            ("PlayRandomClip", "clips"),
            ("ShakeOnImpact", "impactClips"),
            ("ParticleTrigger", "clips"),
            ("IceDestructionAudio", "clips"),
        ];
        let mut found = self.one_shots_of_events(hierarchy, node)?;
        for (name, clips) in SCRIPTS {
            let Some(own) = script(&hierarchy.nodes[node], name) else { continue };
            let settings = self.settings.read(&self.files, &own.at)?.values;
            let clips = pointers(&self.files, &own.at, list(&settings, clips)?)?.iter().map(SoundId::of).collect();
            let other = if name == "ShakeOnImpact" {
                hierarchy.owner(&self.files, &own.at, reference(&settings, "au")?)?
            } else {
                None
            };
            let source = other.unwrap_or(node);
            let at_the_start = name == "PlayRandomClip" && own.is_enabled()?;
            found.push(OneShots { node, source, at_the_start, clips });
        }
        Ok(found)
    }

    fn one_shots_of_events(&self, hierarchy: &Hierarchy, node: usize) -> Result<Vec<OneShots>> {
        let mut found = Vec::new();
        let events = hierarchy.nodes[node].components.iter().filter(|own| own.script.as_deref() == Some("TimeEvent"));
        for own in events {
            let settings = self.settings.read(&self.files, &own.at)?.values;
            for call in calls(&settings, "timeEvent")? {
                let Value::Record(call) = call else { continue };
                if !matches!(call.get("m_MethodName")?, Value::Text(method) if &**method == "PlayOneShot") {
                    continue;
                }
                let clip = reference(record(call, "m_Arguments")?, "m_ObjectArgument")?;
                let source = hierarchy.owner(&self.files, &own.at, reference(call, "m_Target")?)?;
                if let Some((source, clip)) = source.zip(self.files.follow(&own.at, clip)?) {
                    found.push(OneShots { node, source, at_the_start: false, clips: vec![SoundId::of(&clip)] });
                }
            }
        }
        Ok(found)
    }

    pub(super) fn songs(&self, hierarchy: &Hierarchy) -> Result<Songs> {
        let mut found = Songs::default();
        for part in hierarchy.nodes.iter().flat_map(|raw| &raw.components) {
            let song = |settings: &Record, name: &str| -> Result<Option<SoundId>> {
                Ok(self.files.follow(&part.at, reference(settings, name)?)?.as_ref().map(SoundId::of))
            };
            match part.script.as_deref() {
                Some("MapInfo") => {
                    found.of_the_map = song(&self.settings.read(&self.files, &part.at)?.values, "mapMusic")?;
                }
                Some("WeaponPickUp") => {
                    let settings = self.settings.read(&self.files, &part.at)?.values;
                    if settings.integer("sendTheMovementAbility")? >= 0 {
                        found.of_the_boss_weapon = song(&settings, "specialMusic")?;
                        found.when_it_is_gone = song(&settings, "soundEffect")?;
                    }
                }
                _ => {}
            }
        }
        Ok(found)
    }

    pub fn songs_of(&self, level: u32) -> Result<Songs> {
        let name = format!("level{level}");
        let songs = self.songs(&Hierarchy::scene(&self.files, &name)?);
        self.files.close(&name);
        songs
    }

    fn voice_of_the_game(&self, name: &str) -> Result<Voice> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (node, _) = main.find_script(name)?;
        self.voice(&main, node)?.map_or_else(|| fail(format!("{name} has no sound")), Ok)
    }

    pub fn fire(&self) -> Result<Voice> {
        self.voice_of_the_game("FlameAudioHandler")
    }

    pub fn ghost_platform(&self) -> Result<Voice> {
        self.voice_of_the_game("GhostPlatformSound")
    }
}
