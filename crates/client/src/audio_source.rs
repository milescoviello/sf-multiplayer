use sf_maps::sound::SoundId;
use sf_physics::script::clamp;

#[derive(Clone, Debug, PartialEq)]
pub enum Played {
    Clip,
    OneShot(SoundId, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioSource {
    pub clip: Option<SoundId>,
    pub is_playing: bool,
    pub pitch: f32,
    pub pan_stereo: f32,
    volume: f32,
    played: Vec<Played>,
}

impl Default for AudioSource {
    fn default() -> Self {
        Self { clip: None, is_playing: false, pitch: 1.0, pan_stereo: 0.0, volume: 1.0, played: vec![] }
    }
}

impl AudioSource {
    pub fn new(clip: Option<SoundId>, [volume, pitch, pan_stereo]: [f32; 3]) -> Self {
        let mut own = Self { clip, pitch, pan_stereo, ..Self::default() };
        own.set_volume(volume);
        own
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = clamp(volume, 0.0, 1.0);
    }

    pub fn play(&mut self) {
        self.is_playing = true;
        self.played.push(Played::Clip);
    }

    pub fn play_one_shot(&mut self, clip: SoundId, volume: f32) {
        self.played.push(Played::OneShot(clip, volume));
    }

    pub fn take_played(&mut self) -> Vec<Played> {
        std::mem::take(&mut self.played)
    }
}
