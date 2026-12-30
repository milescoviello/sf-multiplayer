use std::collections::HashMap;
use std::sync::Arc;

use fastrand::Rng;
use sf_characters::{Clips, OneShot};
use sf_maps::sound::{Bus, FighterSounds, MapSounds, Sound, SoundId, Sounds, WeaponSounds};
use sf_stage::MapSound;

use crate::mixer::{Origin, Tone, Voice};

const RIGHT_AFTER_THE_SHOT: f32 = 0.1;
const NEAR_HIT_VOLUME: f32 = 0.2;
const VARIATION: f32 = 0.05;
const GHOST_COOLDOWN: f32 = 0.1;
const ICE_COOLDOWN: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Noise {
    OneShot(OneShot),
    Shot { weapon: u8 },
    Hit { weapon: u8, after_seconds: f32, heard: [Option<usize>; 2] },
    Struck,
    Thrown,
    Won { choice: Option<usize> },
    Blocked,
    FellOut,
    StartsTyping,
    StopsTyping,
    Talks,
    TalksOn,
    GhostPlatform,
    BreakingIce,
}

impl From<MapSound> for Noise {
    fn from(sound: MapSound) -> Self {
        match sound {
            MapSound::GhostPlatform => Self::GhostPlatform,
            MapSound::BreakingIce => Self::BreakingIce,
        }
    }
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
    ghost_counter: f32,
    ice_counter: f32,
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
        Noise::Shot { weapon: held } => {
            let Some(sounds) = weapon(held) else { return vec![] };
            (&sounds.shots, sounds.shot_volume)
        }
        Noise::Struck => (&sounds.hits, 1.0),
        Noise::Thrown => (&sounds.throws, 1.0),
        Noise::Won { choice } => {
            let chosen = choice.and_then(|choice| sounds.wins.get(choice)).map(std::slice::from_ref);
            return vec![Cue { choices: chosen.unwrap_or(&sounds.wins), volume: sounds.win_volume }];
        }
        Noise::Blocked => (&sounds.blocks, 1.0),
        Noise::FellOut => (&sounds.deaths_outside, 1.0),
        Noise::StartsTyping => (&sounds.typing_starts, 1.0),
        Noise::StopsTyping => (&sounds.typing_ends, 1.0),
        Noise::Talks => (&sounds.talks, 1.0),
        Noise::TalksOn => (&sounds.talks_on, 1.0),
        Noise::GhostPlatform | Noise::BreakingIce => return vec![],
    };
    vec![Cue { choices, volume }]
}

impl Noises {
    pub fn new(sounds: FighterSounds) -> Self {
        Self { sounds, loaded: HashMap::new(), random: Rng::new(), ghost_counter: 0.0, ice_counter: 0.0 }
    }

    pub fn tone(&mut self, noise: Noise) -> Option<Tone> {
        if let Noise::OneShot(OneShot { tone, .. }) = noise {
            return tone.map(|tone| Tone { pitch: tone.pitch, volume: tone.volume, cutoff: f32::INFINITY, pan: 0.0 });
        }
        let Noise::Shot { weapon } = noise else { return None };
        let sounds = self.sounds.weapons.get(usize::from(weapon))?;
        let mut varied = || (1.0 + (self.random.f32() * 2.0 - 1.0) * VARIATION) * sounds.shot_pitch;
        Some(if sounds.varies {
            Tone { pitch: varied(), volume: varied(), cutoff: f32::INFINITY, pan: 0.0 }
        } else {
            Tone::default()
        })
    }

    pub fn step(&mut self, seconds: f32) {
        self.ghost_counter += seconds;
        self.ice_counter += seconds;
    }

    pub fn voices(
        &mut self,
        Sounding { by, noise }: Sounding,
        files: &Sounds,
        map: &MapSounds,
    ) -> sf_maps::Result<Vec<Voice>> {
        if matches!(noise, Noise::GhostPlatform | Noise::BreakingIce) {
            return self.map_voice(by, noise, map, files);
        }
        let cues = cues(&self.sounds, noise);
        let picked = cues.into_iter().filter_map(|cue| Some((self.random.choice(cue.choices)?.clone(), cue.volume)));
        let picked: Vec<(SoundId, f32)> = picked.collect();
        let origin = by.map_or(Origin::Game, Origin::Player);
        let voice = |(sound, volume): (SoundId, f32)| Ok(Voice::new(self.load(&sound, files)?, volume).from(origin));
        picked.into_iter().map(voice).collect()
    }

    fn map_ready(&self, noise: Noise, cooldown: f32) -> bool {
        match noise {
            Noise::GhostPlatform => self.ghost_counter >= cooldown,
            Noise::BreakingIce => self.ice_counter >= cooldown,
            _ => false,
        }
    }

    fn map_played(&mut self, noise: Noise) {
        match noise {
            Noise::GhostPlatform => self.ghost_counter = 0.0,
            Noise::BreakingIce => self.ice_counter = 0.0,
            _ => {}
        }
    }

    fn map_voice(
        &mut self,
        by: Option<u8>,
        noise: Noise,
        map: &MapSounds,
        files: &Sounds,
    ) -> sf_maps::Result<Vec<Voice>> {
        let (choices, cooldown) = match noise {
            Noise::GhostPlatform => (&map.ghost_platform, GHOST_COOLDOWN),
            Noise::BreakingIce => (&map.ice_destruction, ICE_COOLDOWN),
            _ => return Ok(vec![]),
        };
        if !self.map_ready(noise, cooldown) {
            return Ok(vec![]);
        }
        let Some(sound) = self.random.choice(choices).cloned() else { return Ok(vec![]) };
        self.map_played(noise);
        let origin = by.map_or(Origin::Game, Origin::Player);
        Ok(vec![Voice::new(self.load(&sound, files)?, 1.0).from(origin)])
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

    fn missing(&self, map: &MapSounds) -> Option<SoundId> {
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
        let mut all = fights
            .into_iter()
            .chain(chats)
            .chain(weapons)
            .flatten()
            .chain(map.ghost_platform.iter())
            .chain(map.ice_destruction.iter());
        all.find(|sound| !self.loaded.contains_key(*sound)).cloned()
    }

    pub fn load_next(&mut self, files: &Sounds, map: &MapSounds) -> sf_maps::Result<bool> {
        self.missing(map).map_or(Ok(false), |sound| self.load(&sound, files).map(|_| true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_sound_cooldowns_match_the_game() {
        let mut ghost = Noises::new(FighterSounds::default());
        ghost.step(0.09);
        assert!(!ghost.map_ready(Noise::GhostPlatform, GHOST_COOLDOWN));
        ghost.step(0.02);
        assert!(ghost.map_ready(Noise::GhostPlatform, GHOST_COOLDOWN));
        ghost.map_played(Noise::GhostPlatform);
        assert!(!ghost.map_ready(Noise::GhostPlatform, GHOST_COOLDOWN));

        let mut ice = Noises::new(FighterSounds::default());
        ice.step(0.49);
        assert!(!ice.map_ready(Noise::BreakingIce, ICE_COOLDOWN));
        ice.step(0.02);
        assert!(ice.map_ready(Noise::BreakingIce, ICE_COOLDOWN));
        ice.map_played(Noise::BreakingIce);
        assert!(!ice.map_ready(Noise::BreakingIce, ICE_COOLDOWN));
    }
}
