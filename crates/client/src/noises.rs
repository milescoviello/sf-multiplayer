use std::collections::HashMap;
use std::sync::Arc;

use fastrand::Rng;
use sf_characters::{Clips, OneShot};
use sf_game::chat_manager::ChatClip;
use sf_maps::sound::{Bus, FighterSounds, Sound, SoundId, Sounds, WeaponSounds};

use crate::mixer::{Origin, Tone, Voice};

const RIGHT_AFTER_THE_SHOT: f32 = 0.1;
const NEAR_HIT_VOLUME: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Noise {
    OneShot(OneShot),
    Hit { weapon: u8, after_seconds: f32, heard: [Option<usize>; 2] },
    Won { choice: Option<usize> },
    Chats(ChatClip),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sounding {
    pub by: Option<u8>,
    pub noise: Noise,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hum {
    pub origin: Origin,
    pub sound: Option<SoundId>,
    pub loops: bool,
    pub bus: Bus,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundOfAThing {
    pub origin: Origin,
    pub bus: Bus,
    pub sound: SoundId,
    pub volume: f32,
}

struct Cue<'a> {
    choices: &'a [SoundId],
    volume: f32,
}

pub struct Noises {
    sounds: FighterSounds,
    loaded: HashMap<SoundId, Arc<Sound>>,
    random: Rng,
    soon: Vec<SoundId>,
}

fn clips_of(sounds: &FighterSounds, clips: Clips) -> &[SoundId] {
    let of = |weapon: usize, list: fn(&WeaponSounds) -> &[SoundId]| sounds.weapons.get(weapon).map_or(&[][..], list);
    match clips {
        Clips::Jumps => &sounds.jumps,
        Clips::Lands => &sounds.lands,
        Clips::Steps => &sounds.steps,
        Clips::Throws => &sounds.throws,
        Clips::Swings => &sounds.swings,
        Clips::Deaths => &sounds.deaths,
        Clips::Blocks => &sounds.block_starts,
        Clips::BlockConnects => &sounds.blocks,
        Clips::Punches { weapon: None } => &sounds.hits,
        Clips::Punches { weapon: Some(weapon) } => of(weapon, |own| &own.cuts),
        Clips::Parries { weapon: None } => &sounds.parries,
        Clips::Parries { weapon: Some(weapon) } => of(weapon, |own| &own.clashes),
        Clips::Shots { weapon } => of(weapon, |own| &own.shots),
        Clips::Draws { weapon } => of(weapon, |own| &own.drawn),
        Clips::Drops { weapon } => of(weapon, |own| &own.put_away),
    }
}

fn cues(sounds: &FighterSounds, noise: Noise) -> Vec<Cue<'_>> {
    let weapon = |weapon: u8| sounds.weapons.get(usize::from(weapon));
    let (choices, volume): (&[SoundId], f32) = match noise {
        Noise::OneShot(OneShot { clips, chosen, volume, .. }) => {
            let chosen = clips_of(sounds, clips).get(chosen).map(std::slice::from_ref);
            (chosen.unwrap_or_default(), volume)
        }
        Noise::Hit { weapon: held, after_seconds, heard } => {
            let Some(sounds) = weapon(held) else { return vec![] };
            let near = if after_seconds < RIGHT_AFTER_THE_SHOT { NEAR_HIT_VOLUME } else { 1.0 };
            let volume = sounds.hit_volume * near;
            let chosen = sounds.hits.iter().zip(heard).filter_map(|(choices, chosen)| choices.get(chosen?));
            return chosen.map(|sound| Cue { choices: std::slice::from_ref(sound), volume }).collect();
        }
        Noise::Won { choice } => {
            let chosen = choice.and_then(|choice| sounds.wins.get(choice)).map(std::slice::from_ref);
            return vec![Cue { choices: chosen.unwrap_or(&sounds.wins), volume: sounds.win_volume }];
        }
        Noise::Chats(ChatClip::StartType) => (&sounds.typing_starts, 1.0),
        Noise::Chats(ChatClip::EndType) => (&sounds.typing_ends, 1.0),
        Noise::Chats(ChatClip::StartBubble) => (&sounds.talks, 1.0),
        Noise::Chats(ChatClip::UpdateBubble) => (&sounds.talks_on, 1.0),
    };
    vec![Cue { choices, volume }]
}

impl Noises {
    pub fn new(sounds: FighterSounds) -> Self {
        Self { sounds, loaded: HashMap::new(), random: Rng::new(), soon: vec![] }
    }

    pub fn tone(noise: Noise) -> Option<Tone> {
        let Noise::OneShot(OneShot { tone, .. }) = noise else { return None };
        tone.map(|tone| Tone { pitch: tone.pitch, volume: tone.volume, cutoff: f32::INFINITY, pan: 0.0 })
    }

    pub fn prepare(&mut self, soon: Vec<SoundId>) {
        self.soon = soon;
    }

    pub fn voices(&mut self, Sounding { by, noise }: Sounding, files: &Sounds) -> sf_maps::Result<Vec<Voice>> {
        let cues = cues(&self.sounds, noise);
        let picked = cues.into_iter().filter_map(|cue| Some((self.random.choice(cue.choices)?.clone(), cue.volume)));
        let picked: Vec<(SoundId, f32)> = picked.collect();
        let origin = by.map_or(Origin::Game, Origin::Player);
        let voice = |(sound, volume): (SoundId, f32)| Ok(Voice::new(self.load(&sound, files)?, volume).from(origin));
        picked.into_iter().map(voice).collect()
    }

    pub fn voice_of(&mut self, own: &SoundOfAThing, files: &Sounds) -> sf_maps::Result<Voice> {
        Ok(Voice::new(self.load(&own.sound, files)?, own.volume).from(own.origin).on(own.bus))
    }

    pub fn hums(&mut self, hum: &Hum, files: &Sounds) -> sf_maps::Result<Option<Voice>> {
        let Some(sound) = &hum.sound else { return Ok(None) };
        let voice = Voice::new(self.load(sound, files)?, 1.0).from(hum.origin).on(hum.bus);
        Ok(Some(if hum.loops { voice.repeating() } else { voice }))
    }

    pub fn load(&mut self, sound: &SoundId, files: &Sounds) -> sf_maps::Result<Arc<Sound>> {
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
            [&weapon.shots, &weapon.drawn, &weapon.put_away, &weapon.cuts, &weapon.clashes]
                .into_iter()
                .chain(&weapon.hits)
        });
        let mut all = fights.into_iter().chain(chats).chain(weapons).flatten().chain(&self.soon);
        all.find(|sound| !self.loaded.contains_key(*sound)).cloned()
    }

    pub fn load_next(&mut self, files: &Sounds) -> sf_maps::Result<bool> {
        self.missing().map_or(Ok(false), |sound| self.load(&sound, files).map(|_| true))
    }
}
