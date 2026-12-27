use std::sync::Arc;

use fastrand::Rng;
use sf_maps::sound::Sound;

use crate::mixer::{Mixer, Voice};

const PITCH_PER_SECOND: f32 = 0.5;
const VOLUME_PER_SECOND: f32 = 1.0;

pub struct Music {
    order: Vec<usize>,
    volumes: Vec<f32>,
    at: usize,
    special: bool,
    random: Rng,
}

impl Music {
    pub fn new(volumes: Vec<f32>, seed: u64) -> Self {
        let mut music =
            Self { order: (0..volumes.len()).collect(), volumes, at: 0, special: false, random: Rng::with_seed(seed) };
        music.shuffle();
        music
    }

    /// The game's own shuffle leaves the first song in its place, so the title song always opens.
    fn shuffle(&mut self) {
        for index in (2..self.order.len()).rev() {
            self.order.swap(index, self.random.usize(1..index));
        }
    }

    pub fn play_special(&mut self, mixer: &mut Mixer, song: Option<Arc<Sound>>) {
        self.special = song.is_some();
        if let Some(song) = song {
            mixer.special = Some(Voice::new(song, 0.0).repeating());
        }
    }

    pub fn wants(&self, mixer: &Mixer) -> Option<usize> {
        mixer.song.as_ref().is_none_or(Voice::is_over).then(|| self.order.get(self.at).copied()).flatten()
    }

    pub fn start(&mut self, mixer: &mut Mixer, song: Arc<Sound>) {
        let Some(index) = self.order.get(self.at) else { return };
        let pitch = mixer.song.as_ref().map_or(1.0, |song| song.pitch);
        mixer.song = Some(Voice::new(song, self.volumes[*index]).at_pitch(pitch));
        self.at += 1;
        if self.at == self.order.len() {
            self.at = 0;
            self.shuffle();
        }
    }

    pub fn step(&self, mixer: &mut Mixer, seconds: f32) {
        let towards = if self.special { 1.0 } else { -1.0 };
        if let Some(song) = &mut mixer.song {
            song.pitch = (song.pitch - towards * PITCH_PER_SECOND * seconds).clamp(0.0, 1.0);
        }
        if let Some(special) = &mut mixer.special {
            special.volume = (special.volume + towards * VOLUME_PER_SECOND * seconds).clamp(0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::sound::Sound;

    use super::Music;
    use crate::mixer::Mixer;

    fn sound() -> Arc<Sound> {
        Arc::new(Sound { name: String::new(), channels: 1, rate: 100, samples: vec![1; 100] })
    }

    fn songs_played(music: &mut Music, mixer: &mut Mixer, count: usize) -> Vec<usize> {
        let mut played = Vec::new();
        while played.len() < count {
            if let Some(index) = music.wants(mixer) {
                played.push(index);
                music.start(mixer, sound());
            }
            mixer.fill(&mut [[0.0; 2]; 30], 100);
        }
        played
    }

    #[test]
    fn every_song_plays_once_before_one_comes_again_and_the_first_opens() {
        let (mut music, mut mixer) = (Music::new(vec![0.8; 6], 3), Mixer::default());
        let mut played = songs_played(&mut music, &mut mixer, 6);
        assert_eq!(played[0], 0);
        played.sort_unstable();
        assert_eq!(played, [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_special_song_fades_in_while_the_other_winds_down_and_back() {
        let (mut music, mut mixer) = (Music::new(vec![0.8], 3), Mixer::default());
        music.start(&mut mixer, sound());
        music.play_special(&mut mixer, Some(sound()));
        music.step(&mut mixer, 1.0);
        let state = |mixer: &Mixer| (mixer.song.as_ref().unwrap().pitch, mixer.special.as_ref().unwrap().volume);
        assert_eq!(state(&mixer), (0.5, 1.0));
        music.step(&mut mixer, 1.0);
        assert_eq!(state(&mixer), (0.0, 1.0));
        music.play_special(&mut mixer, None);
        music.step(&mut mixer, 2.0);
        assert_eq!(state(&mixer), (1.0, 0.0));
    }
}
