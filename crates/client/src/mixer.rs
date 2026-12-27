use std::sync::Arc;

use sf_maps::sound::Sound;

#[derive(Clone)]
pub struct Voice {
    sound: Arc<Sound>,
    at: f64,
    pub volume: f32,
    pub pitch: f32,
    repeats: bool,
}

#[derive(Default)]
pub struct Mixer {
    pub song: Option<Voice>,
    pub special: Option<Voice>,
    pub effects: Vec<Voice>,
}

impl Voice {
    pub fn new(sound: Arc<Sound>, volume: f32) -> Self {
        Self { sound, at: 0.0, volume, pitch: 1.0, repeats: false }
    }

    #[must_use]
    pub fn at_pitch(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }

    #[must_use]
    pub fn repeating(self) -> Self {
        Self { repeats: true, ..self }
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

    fn add_to(&mut self, out: &mut [[f32; 2]], rate: u32) {
        let step = f64::from(self.pitch) * f64::from(self.sound.rate) / f64::from(rate);
        for frame in out {
            if self.is_over() {
                return;
            }
            let (whole, part) = (self.at as usize, self.at.fract() as f32);
            for (side, value) in frame.iter_mut().enumerate() {
                let (now, next) = (self.sample(whole, side), self.sample(whole + 1, side));
                *value += (now + (next - now) * part) * self.volume;
            }
            self.at += step;
        }
        if self.repeats && self.frames() > 0 {
            self.at %= self.frames() as f64;
        }
    }
}

impl Mixer {
    pub fn fill(&mut self, out: &mut [[f32; 2]], rate: u32) {
        out.fill([0.0; 2]);
        for voice in self.song.iter_mut().chain(&mut self.special).chain(&mut self.effects) {
            voice.add_to(out, rate);
        }
        self.effects.retain(|voice| !voice.is_over());
        out.iter_mut().flatten().for_each(|value| *value = value.clamp(-1.0, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::sound::Sound;

    use super::{Mixer, Voice};

    fn ramp(rate: u32) -> Arc<Sound> {
        let samples = (0..100).map(|step| step * 100).collect();
        Arc::new(Sound { name: "ramp".into(), channels: 1, rate, samples })
    }

    #[test]
    fn a_sound_keeps_its_speed_on_a_faster_device() {
        let mut mixer = Mixer { effects: vec![Voice::new(ramp(24_000), 0.5)], ..Mixer::default() };
        let mut out = [[0.0; 2]; 64];
        mixer.fill(&mut out, 48_000);
        let expected = 20.0 * 100.0 / 32_768.0 * 0.5;
        assert!((out[40][0] - expected).abs() < 1e-5 && (out[40][1] - expected).abs() < 1e-5, "{:?}", out[40]);
    }

    #[test]
    fn an_effect_ends_and_a_repeating_song_does_not() {
        let song = Voice::new(ramp(48_000), 1.0).repeating();
        let mut mixer = Mixer { special: Some(song), effects: vec![Voice::new(ramp(48_000), 1.0)], song: None };
        let mut out = [[0.0; 2]; 250];
        mixer.fill(&mut out, 48_000);
        assert!(mixer.effects.is_empty());
        assert!((out[210][0] - 10.0 * 100.0 / 32_768.0).abs() < 1e-5);
    }
}
