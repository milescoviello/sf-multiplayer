use crate::audio_source::AudioSource;

#[derive(Clone, Debug, Default)]
pub struct GhostPlatformSound {
    pub au: AudioSource,
    counter: f32,
}

impl GhostPlatformSound {
    pub fn awake(au: AudioSource) -> Self {
        Self { au, counter: 0.0 }
    }

    pub fn update(&mut self, seconds: f32) {
        self.counter += seconds;
    }

    pub fn play_sound(&mut self) {
        const BETWEEN_TWO: f32 = 0.1;
        if self.counter < BETWEEN_TWO {
            return;
        }
        self.counter = 0.0;
        if let Some(clip) = self.au.clip.clone() {
            self.au.play_one_shot(clip, 1.0);
        }
    }
}
