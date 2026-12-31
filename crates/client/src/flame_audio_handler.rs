use sf_physics::script::lerp;

use crate::audio_source::AudioSource;

#[derive(Clone, Debug)]
pub struct FlameAudioHandler {
    pub fire_time: f32,
    pub au: AudioSource,
}

impl FlameAudioHandler {
    pub fn start(au: AudioSource) -> Self {
        Self { fire_time: -1.0, au }
    }

    pub fn update(&mut self, seconds: f32) {
        const PER_SECOND: f32 = 30.0;
        self.fire_time -= seconds;
        let wanted = if self.fire_time > 0.0 { 1.0 } else { 0.0 };
        self.au.set_volume(lerp(self.au.volume(), wanted, seconds * PER_SECOND));
    }

    pub fn add_fire(&mut self, seconds: f32) {
        self.fire_time = seconds;
    }
}
