use std::collections::HashMap;
use std::sync::Arc;

use sf_maps::evaluate;
use sf_maps::sound::{Bus, Buses, Duck, Sound};

use crate::audio_manager::AudioManager;

const SIDES: usize = 2;

pub type Frame = [f32; SIDES];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    Game,
    Player(u8),
    Thing(u64, u16),
    SpecialSong,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub volume: f32,
    pub cutoff: f32,
    pub pitch: f32,
    pub pan: f32,
}

#[derive(Clone)]
pub struct Voice {
    sound: Arc<Sound>,
    at: f64,
    waits: f32,
    pub volume: f32,
    pub pitch: f32,
    repeats: bool,
    pub origin: Origin,
    bus: Bus,
    filters: [f32; SIDES],
}

#[derive(Clone, Copy, Debug)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioLevels {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub black_hole: f32,
}

#[derive(Default)]
struct Ducking {
    level: f32,
}

#[derive(Default)]
pub struct Mixer {
    pub song: Option<Voice>,
    pub special: Option<Voice>,
    pub special2: Option<Voice>,
    pub music_cutoff: Option<f32>,
    pub voices: Vec<Voice>,
    pub tones: HashMap<Origin, Tone>,
    pub buses: Buses,
    pub volumes: Volumes,
    music_ducking: Ducking,
    effects_ducking: Ducking,
    audio: AudioManager,
    mixed: [Vec<Frame>; 4],
}

impl Default for Tone {
    fn default() -> Self {
        Self { volume: 1.0, cutoff: f32::INFINITY, pitch: 1.0, pan: 0.0 }
    }
}

impl Default for Volumes {
    fn default() -> Self {
        Self { master: 100.0, music: 100.0, effects: 100.0 }
    }
}

fn factor(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 20.0)
}

impl Tone {
    fn sides(&self) -> Frame {
        [1.0 - self.pan, 1.0 + self.pan].map(|side| side.clamp(0.0, 1.0) * self.volume)
    }
}

impl Voice {
    pub fn new(sound: Arc<Sound>, volume: f32) -> Self {
        let (origin, bus) = (Origin::Game, Bus::Effects);
        Self { sound, at: 0.0, waits: 0.0, volume, pitch: 1.0, repeats: false, origin, bus, filters: [0.0; SIDES] }
    }

    #[must_use]
    pub fn from_the_special_song(self) -> Self {
        Self { origin: Origin::SpecialSong, bus: Bus::Music, ..self }
    }

    #[must_use]
    pub fn at_pitch(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }

    #[must_use]
    pub fn repeating(self) -> Self {
        Self { repeats: true, ..self }
    }

    #[must_use]
    pub fn after(self, seconds: f32) -> Self {
        Self { waits: seconds, ..self }
    }

    #[must_use]
    pub fn from(self, origin: Origin) -> Self {
        Self { origin, ..self }
    }

    #[must_use]
    pub fn on(self, bus: Bus) -> Self {
        Self { bus, ..self }
    }

    fn frames(&self) -> usize {
        self.sound.samples.len() / self.sound.channels
    }

    pub fn is_over(&self) -> bool {
        !self.repeats && self.at >= self.frames() as f64
    }

    fn sample(&self, frame: usize, side: usize) -> f32 {
        let frames = self.frames();
        let frame = if self.repeats { frame % frames.max(1) } else { frame };
        let channel = side.min(self.sound.channels - 1);
        let sample = self.sound.samples.get(frame * self.sound.channels + channel);
        sample.map_or(0.0, |sample| f32::from(*sample) / 32_768.0)
    }

    fn add_to(&mut self, out: &mut [Frame], rate: u32, tone: Tone) {
        let late = ((self.waits * rate as f32) as usize).min(out.len());
        self.waits -= late as f32 / rate as f32;
        let step = f64::from(self.pitch * tone.pitch) * f64::from(self.sound.rate) / f64::from(rate);
        let sides = tone.sides();
        let coefficient = if tone.cutoff.is_finite() {
            (1.0 - (-std::f32::consts::TAU * tone.cutoff / rate as f32).exp()).clamp(0.0, 1.0)
        } else {
            1.0
        };
        for frame in &mut out[late..] {
            if self.is_over() {
                return;
            }
            let (whole, part) = (self.at as usize, self.at.fract() as f32);
            for (side, value) in frame.iter_mut().enumerate() {
                let (now, next) = (self.sample(whole, side), self.sample(whole + 1, side));
                let mut sample = now + (next - now) * part;
                if coefficient < 1.0 {
                    let filter = &mut self.filters[side];
                    *filter += (sample - *filter) * coefficient;
                    sample = *filter;
                }
                *value += sample * self.volume * sides[side];
            }
            self.at += step;
        }
        if self.repeats && self.frames() > 0 {
            self.at %= self.frames() as f64;
        }
    }
}

impl Ducking {
    fn quieter(&mut self, duck: &Duck, other: Frame, rate: f32) -> f32 {
        const QUIETEST: f32 = 1e-5;
        let loud = other.iter().fold(0.0_f32, |most, side| most.max(side.abs())) * duck.share_of_the_other;
        let seconds = if loud > self.level { duck.attack_seconds } else { duck.release_seconds };
        self.level += (loud - self.level) * (1.0 - (-1.0 / (seconds.max(QUIETEST) * rate)).exp());
        let over = 20.0 * self.level.max(QUIETEST).log10() - duck.threshold;
        let half = duck.knee / 2.0;
        let above = if over <= -half {
            0.0
        } else if over < half {
            (over + half).powi(2) / (2.0 * duck.knee)
        } else {
            over
        };
        factor(duck.gain - above * (1.0 - 1.0 / duck.ratio.max(1.0)))
    }
}

impl Mixer {
    fn mixed_on(&mut self, bus: Bus) -> &mut Vec<Frame> {
        &mut self.mixed[bus as usize]
    }

    fn decibels(&self, option: f32) -> f32 {
        if self.buses.decibels_of_an_option.keys.is_empty() {
            0.0
        } else {
            evaluate(&self.buses.decibels_of_an_option, option)
        }
    }

    fn mix_the_voices(&mut self, length: usize, rate: u32) {
        for bus in &mut self.mixed {
            bus.clear();
            bus.resize(length, [0.0; SIDES]);
        }
        let mut songs = [self.song.take(), self.special.take(), self.special2.take()];
        for (index, song) in songs.iter_mut().enumerate() {
            if let Some(song) = song {
                let tone = if index == 0 {
                    Tone { cutoff: self.music_cutoff.unwrap_or(f32::INFINITY), ..Tone::default() }
                } else {
                    Tone::default()
                };
                song.add_to(self.mixed_on(Bus::Music), rate, tone);
            }
        }
        [self.song, self.special, self.special2] = songs;
        let mut voices = std::mem::take(&mut self.voices);
        for voice in &mut voices {
            let tone = self.tones.get(&voice.origin).copied().unwrap_or_default();
            voice.add_to(self.mixed_on(voice.bus), rate, tone);
        }
        voices.retain(|voice| !voice.is_over());
        self.voices = voices;
    }

    fn configure_audio(&mut self) {
        if !self.audio.configured() {
            let current = [
                self.decibels(self.volumes.master),
                self.decibels(self.volumes.music),
                self.decibels(self.volumes.effects),
            ];
            self.audio.initialize(current);
        }
        let curve = self.buses.decibels_of_an_option.clone();
        self.audio.set_mixers(&curve, self.volumes);
    }

    pub fn set_buses(&mut self, buses: Buses) {
        self.buses = buses;
        self.audio.start();
        self.configure_audio();
    }

    pub fn set_volumes(&mut self, volumes: Volumes) {
        self.volumes = volumes;
        self.configure_audio();
    }

    pub fn fill(&mut self, out: &mut [Frame], rate: u32) {
        if self.audio.configured() {
            let seconds = out.len() as f32 / rate as f32;
            let levels = self.audio.update(seconds);
            self.fill_with_levels(out, rate, levels);
        } else {
            let levels = AudioLevels {
                master: self.decibels(self.volumes.master),
                music: self.decibels(self.volumes.music),
                effects: self.decibels(self.volumes.effects),
                black_hole: self.decibels(self.volumes.effects),
            };
            self.fill_with_levels(out, rate, levels);
        }
    }

    fn fill_with_levels(&mut self, out: &mut [Frame], rate: u32, levels: AudioLevels) {
        self.mix_the_voices(out.len(), rate);
        let master = factor(levels.master);
        let effects = factor(levels.effects);
        let music = factor(levels.music);
        let black_hole = factor(levels.black_hole);
        let rate = rate as f32;
        for (index, out) in out.iter_mut().enumerate() {
            let on = |bus: Bus| self.mixed[bus as usize][index];
            let hole = on(Bus::BlackHole).map(|side| side * black_hole);
            let quiet_music = self.music_ducking.quieter(&self.buses.music_ducks, hole, rate) * music;
            let quiet_effects = self.effects_ducking.quieter(&self.buses.effects_duck, hole, rate) * effects;
            for (side, value) in out.iter_mut().enumerate() {
                let mixed = on(Bus::Music)[side] * quiet_music + on(Bus::Effects)[side] * quiet_effects + hole[side];
                *value = (mixed * master + on(Bus::Unmixed)[side]).clamp(-1.0, 1.0);
            }
        }
    }

    pub fn silence(&mut self, is_gone: impl Fn(&Origin) -> bool) {
        self.voices.retain(|voice| !is_gone(&voice.origin));
        self.tones.retain(|origin, _| !is_gone(origin));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::sound::{Bus, Buses, Duck, Sound};

    use super::{Mixer, Origin, Tone, Voice};

    fn ramp(rate: u32) -> Arc<Sound> {
        let samples = (0..100).map(|step| step * 100).collect();
        Arc::new(Sound { name: "ramp".into(), channels: 1, rate, samples })
    }

    fn steady(value: i16) -> Arc<Sound> {
        Arc::new(Sound { name: "steady".into(), channels: 1, rate: 1000, samples: vec![value; 4000] })
    }

    #[test]
    fn a_sound_keeps_its_speed_on_a_faster_device() {
        let mut mixer = Mixer { voices: vec![Voice::new(ramp(24_000), 0.5)], ..Mixer::default() };
        let mut out = [[0.0; 2]; 64];
        mixer.fill(&mut out, 48_000);
        let expected = 20.0 * 100.0 / 32_768.0 * 0.5;
        assert!((out[40][0] - expected).abs() < 1e-5 && (out[40][1] - expected).abs() < 1e-5, "{:?}", out[40]);
    }

    #[test]
    fn an_effect_ends_and_a_repeating_song_does_not() {
        let song = Voice::new(ramp(48_000), 1.0).repeating();
        let mut mixer = Mixer { special: Some(song), voices: vec![Voice::new(ramp(48_000), 1.0)], ..Mixer::default() };
        let mut out = [[0.0; 2]; 250];
        mixer.fill(&mut out, 48_000);
        assert!(mixer.voices.is_empty());
        assert!((out[210][0] - 10.0 * 100.0 / 32_768.0).abs() < 1e-5);
    }

    #[test]
    fn a_source_changes_what_it_already_plays_and_a_sound_can_wait() {
        let voice = Voice::new(steady(16_384), 1.0).from(Origin::Player(1)).after(0.01);
        let mut mixer = Mixer { voices: vec![voice], ..Mixer::default() };
        let mut out = [[0.0; 2]; 20];
        mixer.fill(&mut out, 1000);
        assert_eq!((out[9], out[10]), ([0.0; 2], [0.5; 2]));
        mixer.tones.insert(Origin::Player(1), Tone { volume: 0.5, cutoff: f32::INFINITY, pitch: 1.0, pan: 1.0 });
        mixer.fill(&mut out, 1000);
        assert_eq!(out[0], [0.0, 0.25]);
        mixer.silence(|origin| *origin == Origin::Player(1));
        mixer.fill(&mut out, 1000);
        assert_eq!(out[0], [0.0; 2]);
    }

    #[test]
    fn a_low_pass_filter_smooths_only_where_it_is_enabled() {
        let voice = || Voice::new(steady(16_384), 1.0).from(Origin::Player(1));
        let mut filtered = Mixer { voices: vec![voice()], ..Mixer::default() };
        filtered.tones.insert(Origin::Player(1), Tone { volume: 1.0, cutoff: 100.0, pitch: 1.0, pan: 0.0 });
        let mut out = [[0.0; 2]; 32];
        filtered.fill(&mut out, 1000);
        assert!(out[0][0] < 0.5 && out[31][0] > out[0][0], "{out:?}");
        let mut open = Mixer { voices: vec![voice()], ..Mixer::default() };
        open.fill(&mut out, 1000);
        assert_eq!(out[31], [0.5; 2]);
    }

    #[test]
    fn the_black_hole_drowns_everything_else() {
        let duck = Duck {
            threshold: -30.0,
            ratio: 10.0,
            attack_seconds: 0.01,
            release_seconds: 0.1,
            knee: 10.0,
            share_of_the_other: 1.0,
            ..Duck::default()
        };
        let buses = Buses { effects_duck: duck, music_ducks: duck, ..Buses::default() };
        let mut mixer = Mixer { voices: vec![Voice::new(steady(16_384), 1.0)], buses, ..Mixer::default() };
        let mut out = [[0.0; 2]; 500];
        mixer.fill(&mut out, 1000);
        assert_eq!(out[499], [0.5; 2]);
        mixer.voices.push(Voice::new(steady(8_192), 1.0).on(Bus::BlackHole));
        mixer.fill(&mut out, 1000);
        let left = out[499][0] - 0.25;
        assert!((0.05..0.1).contains(&left), "{left} is left of 0.5");
    }
}
