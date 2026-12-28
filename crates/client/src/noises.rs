use std::collections::HashMap;
use std::sync::Arc;

use fastrand::Rng;
use sf_maps::sound::{Bus, FighterSounds, Sound, SoundId, Sounds};

use crate::mixer::{Origin, Tone, Voice};

const RIGHT_AFTER_THE_SHOT: f32 = 0.1;
const NEAR_HIT_VOLUME: f32 = 0.2;
const VARIATION: f32 = 0.05;
const STEP_SOUNDS_AFTER: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Noise {
    Shot { weapon: u8 },
    Hit { weapon: u8, after_seconds: f32 },
    Drawn { weapon: u8 },
    PutAway { weapon: u8 },
    Struck { weapon: Option<u8> },
    Stepped { strength: f32 },
    Thrown,
    Won,
    Jumped,
    Landed,
    Swung,
    Parried,
    BlockStarted,
    Blocked,
    Died,
    FellOut,
    StartsTyping,
    StopsTyping,
    Talks,
    TalksOn,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sounding {
    pub by: Option<u8>,
    pub noise: Noise,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hum {
    pub origin: Origin,
    pub sound: SoundId,
    pub loops: bool,
    pub bus: Bus,
    pub tone: Tone,
}

struct Cue<'a> {
    choices: &'a [SoundId],
    volume: f32,
}

pub struct Noises {
    sounds: FighterSounds,
    loaded: HashMap<SoundId, Arc<Sound>>,
    random: Rng,
}

fn cues(sounds: &FighterSounds, noise: Noise) -> Vec<Cue<'_>> {
    let weapon = |weapon: u8| sounds.weapons.get(usize::from(weapon));
    let (choices, volume) = match noise {
        Noise::Hit { weapon: held, after_seconds } => {
            let Some(sounds) = weapon(held) else { return vec![] };
            let near = if after_seconds < RIGHT_AFTER_THE_SHOT { NEAR_HIT_VOLUME } else { 1.0 };
            let volume = sounds.hit_volume * near;
            return sounds.hits.iter().map(|choices| Cue { choices, volume }).collect();
        }
        Noise::Shot { weapon: held } => {
            let Some(sounds) = weapon(held) else { return vec![] };
            (&sounds.shots, sounds.shot_volume)
        }
        Noise::Drawn { weapon: held } => (weapon(held).map_or(&sounds.throws, |own| &own.drawn), 1.0),
        Noise::PutAway { weapon: held } => (weapon(held).map_or(&sounds.throws, |own| &own.put_away), 1.0),
        Noise::Struck { weapon: held } => (held.and_then(weapon).map_or(&sounds.hits, |own| &own.cuts), 1.0),
        Noise::Stepped { strength } => (&sounds.steps, 0.2 * strength),
        Noise::Thrown => (&sounds.throws, 1.0),
        Noise::Won => (&sounds.wins, sounds.win_volume),
        Noise::Jumped => (&sounds.jumps, 1.0),
        Noise::Landed => (&sounds.lands, 0.4),
        Noise::Swung => (&sounds.swings, 0.5),
        Noise::Parried => (&sounds.parries, 1.0),
        Noise::BlockStarted => (&sounds.block_starts, 1.0),
        Noise::Blocked => (&sounds.blocks, 1.0),
        Noise::Died => (&sounds.deaths, 1.0),
        Noise::FellOut => (&sounds.deaths_outside, 1.0),
        Noise::StartsTyping => (&sounds.typing_starts, 1.0),
        Noise::StopsTyping => (&sounds.typing_ends, 1.0),
        Noise::Talks => (&sounds.talks, 1.0),
        Noise::TalksOn => (&sounds.talks_on, 1.0),
    };
    vec![Cue { choices, volume }]
}

impl Noises {
    pub fn new(sounds: FighterSounds) -> Self {
        Self { sounds, loaded: HashMap::new(), random: Rng::new() }
    }

    /// The game multiplies the volume by the pitch setting too.
    pub fn tone(&mut self, noise: Noise) -> Option<Tone> {
        let Noise::Shot { weapon } = noise else { return None };
        let sounds = self.sounds.weapons.get(usize::from(weapon))?;
        let mut varied = || (1.0 + (self.random.f32() * 2.0 - 1.0) * VARIATION) * sounds.shot_pitch;
        Some(if sounds.varies {
            Tone { pitch: varied(), volume: varied(), cutoff: f32::INFINITY, pan: 0.0 }
        } else {
            Tone::default()
        })
    }

    pub fn voices(&mut self, Sounding { by, noise }: Sounding, files: &Sounds) -> sf_maps::Result<Vec<Voice>> {
        let cues = cues(&self.sounds, noise);
        let picked = cues.into_iter().filter_map(|cue| Some((self.random.choice(cue.choices)?.clone(), cue.volume)));
        let picked: Vec<(SoundId, f32)> = picked.collect();
        let waits = if matches!(noise, Noise::Stepped { .. }) { STEP_SOUNDS_AFTER } else { 0.0 };
        let origin = by.map_or(Origin::Game, Origin::Player);
        let voice = |(sound, volume): (SoundId, f32)| {
            Ok(Voice::new(self.load(&sound, files)?, volume).after(waits).from(origin))
        };
        picked.into_iter().map(voice).collect()
    }

    pub fn hums(&mut self, hum: &Hum, files: &Sounds) -> sf_maps::Result<Voice> {
        let voice = Voice::new(self.load(&hum.sound, files)?, 1.0).from(hum.origin).on(hum.bus);
        Ok(if hum.loops { voice.repeating() } else { voice })
    }

    fn load(&mut self, sound: &SoundId, files: &Sounds) -> sf_maps::Result<Arc<Sound>> {
        if let Some(loaded) = self.loaded.get(sound) {
            return Ok(loaded.clone());
        }
        let loaded = Arc::new(files.load(sound)?);
        self.loaded.insert(sound.clone(), loaded.clone());
        Ok(loaded)
    }

    fn missing(&self) -> Option<SoundId> {
        let FighterSounds { throws, wins, jumps, lands, steps, swings, hits, parries, .. } = &self.sounds;
        let FighterSounds { block_starts, blocks, deaths, typing_starts, typing_ends, talks, talks_on, .. } =
            &self.sounds;
        let fights = [jumps, lands, steps, swings, hits, parries, block_starts, blocks, deaths, throws, wins];
        let chats = [typing_starts, typing_ends, talks, talks_on];
        let weapons = self.sounds.weapons.iter().flat_map(|weapon| {
            [&weapon.shots, &weapon.drawn, &weapon.put_away, &weapon.cuts].into_iter().chain(&weapon.hits)
        });
        let mut all = fights.into_iter().chain(chats).chain(weapons).flatten();
        all.find(|sound| !self.loaded.contains_key(*sound)).cloned()
    }

    pub fn load_next(&mut self, files: &Sounds) -> sf_maps::Result<bool> {
        self.missing().map_or(Ok(false), |sound| self.load(&sound, files).map(|_| true))
    }
}
