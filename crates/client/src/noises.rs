use std::collections::HashMap;
use std::sync::Arc;

use fastrand::Rng;
use sf_maps::sound::{FighterSounds, Sound, SoundId, Sounds};

use crate::mixer::Voice;

const RIGHT_AFTER_THE_SHOT: f32 = 0.1;
const NEAR_HIT_VOLUME: f32 = 0.2;
const VARIATION: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Noise {
    Shot { weapon: u8 },
    Hit { weapon: u8, after_seconds: f32 },
    Drawn { weapon: u8 },
    PutAway { weapon: u8 },
    Thrown,
    Won,
}

struct Cue<'a> {
    choices: &'a [SoundId],
    volume: f32,
    pitch: f32,
}

pub struct Noises {
    sounds: FighterSounds,
    loaded: HashMap<SoundId, Arc<Sound>>,
    random: Rng,
}

impl Noises {
    pub fn new(sounds: FighterSounds) -> Self {
        Self { sounds, loaded: HashMap::new(), random: Rng::new() }
    }

    fn cues(&mut self, noise: Noise) -> Vec<Cue<'_>> {
        let one = |choices| vec![Cue { choices, volume: 1.0, pitch: 1.0 }];
        let mut varied = || 1.0 + (self.random.f32() * 2.0 - 1.0) * VARIATION;
        let variation = [varied(), varied()];
        let weapon = |weapon: u8| self.sounds.weapons.get(usize::from(weapon));
        match noise {
            Noise::Thrown => one(&self.sounds.throws),
            Noise::Won => vec![Cue { choices: &self.sounds.wins, volume: self.sounds.win_volume, pitch: 1.0 }],
            Noise::Drawn { weapon: held } => weapon(held).map_or(vec![], |sounds| one(&sounds.drawn)),
            Noise::PutAway { weapon: held } => weapon(held).map_or(vec![], |sounds| one(&sounds.put_away)),
            Noise::Shot { weapon: held } => weapon(held).map_or(vec![], |sounds| {
                // The game scales the volume by the pitch setting too.
                let [pitch, volume] = variation.map(|part| if sounds.varies { part * sounds.shot_pitch } else { 1.0 });
                vec![Cue { choices: &sounds.shots, volume: volume * sounds.shot_volume, pitch }]
            }),
            Noise::Hit { weapon: held, after_seconds } => weapon(held).map_or(vec![], |sounds| {
                let near = if after_seconds < RIGHT_AFTER_THE_SHOT { NEAR_HIT_VOLUME } else { 1.0 };
                let cue = |choices| Cue { choices, volume: sounds.hit_volume * near, pitch: 1.0 };
                sounds.hits.iter().map(|choices| cue(choices.as_slice())).collect()
            }),
        }
    }

    pub fn voices(&mut self, noise: Noise, files: &Sounds) -> sf_maps::Result<Vec<Voice>> {
        let picked: Vec<(SoundId, f32, f32)> = {
            let mut random = self.random.fork();
            let cues = self.cues(noise);
            let picked =
                cues.into_iter().filter_map(|cue| Some((random.choice(cue.choices)?.clone(), cue.volume, cue.pitch)));
            picked.collect()
        };
        let mut voices = Vec::with_capacity(picked.len());
        for (sound, volume, pitch) in picked {
            voices.push(Voice::new(self.load(&sound, files)?, volume).at_pitch(pitch));
        }
        Ok(voices)
    }

    fn load(&mut self, sound: &SoundId, files: &Sounds) -> sf_maps::Result<Arc<Sound>> {
        if let Some(loaded) = self.loaded.get(sound) {
            return Ok(loaded.clone());
        }
        let loaded = Arc::new(files.load(sound)?);
        self.loaded.insert(sound.clone(), loaded.clone());
        Ok(loaded)
    }

    pub fn load_next(&mut self, files: &Sounds) -> sf_maps::Result<bool> {
        let weapons = self.sounds.weapons.iter();
        let choices = weapons.flat_map(|weapon| {
            [&weapon.shots, &weapon.drawn, &weapon.put_away].into_iter().chain(&weapon.hits).flatten()
        });
        let missing = choices
            .chain(&self.sounds.throws)
            .chain(&self.sounds.wins)
            .find(|sound| !self.loaded.contains_key(*sound))
            .cloned();
        missing.map_or(Ok(false), |sound| self.load(&sound, files).map(|_| true))
    }
}
