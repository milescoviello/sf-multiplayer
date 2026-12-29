use std::sync::Arc;

use fastrand::Rng;
use sf_maps::sound::Sound;

use crate::mixer::{Mixer, Origin, Tone, Voice};

const PITCH_PER_SECOND: f32 = 0.5;
const VOLUME_PER_SECOND: f32 = 1.0;
const FADE_OUT_PER_SECOND: f32 = 10.0;
const LOW_PASS_PER_SECOND: f32 = 15.0;
const MENU_CUTOFF: f32 = 600.0;
const GAME_CUTOFF: f32 = 22_000.0;

pub struct Music {
    order: Vec<usize>,
    volumes: Vec<f32>,
    at: usize,
    special: [bool; 2],
    fade_out_type: i32,
    has_started: bool,
    random: Rng,
}

impl Music {
    pub fn new(volumes: Vec<f32>, seed: u64) -> Self {
        let mut music = Self {
            order: (0..volumes.len()).collect(),
            volumes,
            at: 0,
            special: [false; 2],
            fade_out_type: 0,
            has_started: false,
            random: Rng::with_seed(seed),
        };
        music.shuffle();
        music
    }

    fn shuffle(&mut self) {
        for index in (2..self.order.len()).rev() {
            self.order.swap(index, self.random.usize(1..index));
        }
    }

    pub fn start_music(&mut self, mixer: &mut Mixer, song: Arc<Sound>) {
        self.has_started = true;
        mixer.music_cutoff.get_or_insert(GAME_CUTOFF);
        self.play_current(mixer, song);
    }

    pub fn wants(&self, mixer: &Mixer) -> Option<usize> {
        if !self.has_started || self.order.is_empty() || !mixer.song.as_ref().is_none_or(Voice::is_over) {
            return None;
        }
        Some(self.order[(self.at + 1) % self.order.len()])
    }

    fn play_current(&mut self, mixer: &mut Mixer, song: Arc<Sound>) {
        let Some(index) = self.order.get(self.at) else { return };
        let pitch = mixer.song.as_ref().map_or(1.0, |song| song.pitch);
        mixer.song = Some(Voice::new(song, self.volumes[*index]).at_pitch(pitch));
    }

    pub fn play_next(&mut self, mixer: &mut Mixer, song: Arc<Sound>) {
        if self.order.is_empty() {
            return;
        }
        self.at = (self.at + 1) % self.order.len();
        if self.at == 0 {
            self.shuffle();
        }
        self.play_current(mixer, song);
    }

    pub fn play_special(&mut self, mixer: &mut Mixer, song: Arc<Sound>, fade_out_type: i32, audio_source: usize) {
        self.fade_out_type = fade_out_type;
        match audio_source {
            0 => {
                self.special = [true, false];
                mixer.special = Some(Voice::new(song, 0.0).repeating());
            }
            1 => {
                self.special = [false, true];
                mixer.special2 = Some(Voice::new(song, 0.0).repeating());
            }
            _ => {}
        }
    }

    pub fn stop_playing_special_song(&mut self) {
        self.special = [false; 2];
    }

    fn special_song_update(&mut self, mixer: &mut Mixer, seconds: f32) {
        for (index, voice) in [&mut mixer.special, &mut mixer.special2].into_iter().enumerate() {
            if let Some(voice) = voice {
                let towards = if self.special[index] { 1.0 } else { -1.0 };
                voice.volume = (voice.volume + towards * VOLUME_PER_SECOND * seconds).clamp(0.0, 1.0);
            }
        }
        let volume = mixer.special2.as_ref().map_or(0.0, |voice| voice.volume);
        mixer.tones.insert(Origin::SpecialSong, Tone { volume, ..Tone::default() });
        let any_special = self.special.into_iter().any(|playing| playing);
        if let Some(song) = &mut mixer.song {
            if any_special && self.fade_out_type == 0 {
                song.pitch = (song.pitch - PITCH_PER_SECOND * seconds).clamp(0.0, 1.0);
            } else if !any_special && song.pitch < 1.0 {
                song.pitch = (song.pitch + PITCH_PER_SECOND * seconds).clamp(0.0, 1.0);
            }
        }
    }

    pub fn fade_out_volume(&self, mixer: &mut Mixer, unscaled_seconds: f32) -> bool {
        let mut all_zero = true;
        for voice in [&mut mixer.special, &mut mixer.special2, &mut mixer.song].into_iter().flatten() {
            voice.volume = (voice.volume - unscaled_seconds * FADE_OUT_PER_SECOND).clamp(0.0, 1.0);
            all_zero &= voice.volume == 0.0;
        }
        all_zero
    }

    pub fn update(&mut self, mixer: &mut Mixer, seconds: f32, unscaled_seconds: f32, in_menu: bool, paused: bool) {
        if !self.has_started {
            return;
        }
        self.special_song_update(mixer, seconds);
        let current = mixer.music_cutoff.unwrap_or(GAME_CUTOFF);
        let target = if in_menu || paused { MENU_CUTOFF } else { GAME_CUTOFF };
        let share = (unscaled_seconds * LOW_PASS_PER_SECOND).clamp(0.0, 1.0);
        mixer.music_cutoff = Some(current + (target - current) * share);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::sound::Sound;

    use super::{GAME_CUTOFF, MENU_CUTOFF, Music};
    use crate::mixer::{Mixer, Origin, Voice};

    fn sound() -> Arc<Sound> {
        Arc::new(Sound { name: String::new(), channels: 1, rate: 100, samples: vec![1; 100] })
    }

    fn songs_played(music: &mut Music, mixer: &mut Mixer, count: usize) -> Vec<usize> {
        let mut played = vec![0];
        music.start_music(mixer, sound());
        while played.len() < count {
            if let Some(index) = music.wants(mixer) {
                played.push(index);
                music.play_next(mixer, sound());
            }
            mixer.fill(&mut [[0.0; 2]; 30], 100);
        }
        played
    }

    #[test]
    fn every_song_plays_once_before_one_comes_again_and_the_first_opens() {
        let (mut music, mut mixer) = (Music::new(vec![0.8; 6], 3), Mixer::default());
        let played = songs_played(&mut music, &mut mixer, 12);
        assert_eq!(played[0], 0);
        for cycle in played.as_chunks::<6>().0 {
            let mut cycle = cycle.to_vec();
            cycle.sort_unstable();
            assert_eq!(cycle, [0, 1, 2, 3, 4, 5]);
        }
    }

    #[test]
    fn a_special_song_fades_in_while_the_other_winds_down_and_back() {
        let (mut music, mut mixer) = (Music::new(vec![0.8], 3), Mixer::default());
        music.start_music(&mut mixer, sound());
        music.play_special(&mut mixer, sound(), 0, 0);
        music.update(&mut mixer, 1.0, 1.0, false, false);
        let state = |mixer: &Mixer| (mixer.song.as_ref().unwrap().pitch, mixer.special.as_ref().unwrap().volume);
        assert_eq!(state(&mixer), (0.5, 1.0));
        music.update(&mut mixer, 1.0, 1.0, false, false);
        assert_eq!(state(&mixer), (0.0, 1.0));
        music.stop_playing_special_song();
        music.update(&mut mixer, 2.0, 2.0, false, false);
        assert_eq!(state(&mixer), (1.0, 0.0));
    }

    #[test]
    fn two_special_sources_and_menu_filter_follow_the_game() {
        let (mut music, mut mixer) = (Music::new(vec![0.8], 3), Mixer::default());
        music.start_music(&mut mixer, sound());
        music.play_special(&mut mixer, sound(), 0, 0);
        music.play_special(&mut mixer, sound(), 0, 1);
        music.update(&mut mixer, 1.0, 1.0, false, false);
        assert_eq!(mixer.special.as_ref().unwrap().volume, 0.0);
        assert_eq!(mixer.special2.as_ref().unwrap().volume, 1.0);
        assert_eq!(mixer.tones[&Origin::SpecialSong].volume, 1.0);
        assert_eq!(mixer.song.as_ref().unwrap().pitch, 0.5);
        music.update(&mut mixer, 0.0, 1.0, true, false);
        assert_eq!(mixer.music_cutoff, Some(MENU_CUTOFF));
        music.update(&mut mixer, 0.0, 1.0, false, true);
        assert_eq!(mixer.music_cutoff, Some(MENU_CUTOFF));
        music.update(&mut mixer, 0.0, 1.0, false, false);
        assert_eq!(mixer.music_cutoff, Some(GAME_CUTOFF));
    }

    #[test]
    fn fade_out_volume_reaches_zero_on_every_music_voice() {
        let music = Music::new(vec![0.8], 3);
        let mut mixer = Mixer::default();
        mixer.song = Some(Voice::new(sound(), 0.2));
        mixer.special = Some(Voice::new(sound(), 0.2));
        mixer.special2 = Some(Voice::new(sound(), 0.2));
        assert!(!music.fade_out_volume(&mut mixer, 0.01));
        assert!(music.fade_out_volume(&mut mixer, 0.02));
        assert!(music.fade_out_volume(&mut mixer, 0.01));
    }
}
