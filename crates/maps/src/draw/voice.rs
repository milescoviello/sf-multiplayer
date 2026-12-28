use super::Art;
use crate::extract::MAIN_SCENE;
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::extract::scripts;
use crate::managed::Value;
use crate::sound::{Bus, SoundId};
use crate::unity::{Pointer, Reader, Result, fail};

const AUDIO_SOURCE: i32 = 82;
const AUDIO_LOW_PASS_FILTER: i32 = 169;

#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub node: usize,
    pub sounds: Vec<SoundId>,
    pub loops: bool,
    pub volume: f32,
    pub cutoff: f32,
    pub pitch: f32,
    pub pitch_varies: [f32; 2],
    pub pan: f32,
    pub bus: Bus,
    pub grows_with_speed: Option<[f32; 2]>,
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

impl Art {
    pub(super) fn voice(&self, node: usize, raw: &RawNode) -> Result<Option<Voice>> {
        let Some(source) = AudioSource::of(&self.files, raw)?.filter(|source| source.enabled) else { return Ok(None) };
        let script = |name: &str| raw.components.iter().find(|part| part.script.as_deref() == Some(name));
        let mut sounds: Vec<SoundId> = source.sound.iter().map(SoundId::of).collect();
        let mut loops = source.loops;
        if let Some(random) = script("PlayRandomClip") {
            let settings = self.settings.read(&self.files, &random.at)?.values;
            let Value::List(clips) = settings.get("clips")? else { return fail("no list of sounds") };
            for clip in clips {
                let Value::Reference(clip) = clip else { return fail("a sound that is no object") };
                sounds.extend(self.files.follow(&random.at, *clip)?.as_ref().map(SoundId::of));
            }
            loops = false;
        } else if !source.plays_at_once {
            return Ok(None);
        }
        let pitch_varies = match script("RandomPitch") {
            Some(random) => {
                let settings = self.settings.read(&self.files, &random.at)?.values;
                [settings.number("min")?, settings.number("max")?]
            }
            None => [1.0; 2],
        };
        let grows_with_speed = match script("ChainSounds") {
            Some(chain) => {
                let settings = self.settings.read(&self.files, &chain.at)?.values;
                Some([settings.number("multiplier")?, settings.number("lerpSpeed")?])
            }
            None => None,
        };
        let AudioSource { volume, cutoff, pitch, pan, bus, .. } = source;
        let voice = Voice { node, sounds, loops, volume, cutoff, pitch, pitch_varies, pan, bus, grows_with_speed };
        Ok((!voice.sounds.is_empty()).then_some(voice))
    }

    pub fn fire(&self) -> Result<Voice> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (node, _) = main.find_script("FlameAudioHandler")?;
        self.voice(node, &main.nodes[node])?.map_or_else(|| fail("the fire has no sound"), Ok)
    }
}
