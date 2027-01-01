use sf_maps::UnityRandom;
use sf_maps::sound::{Song, SoundId};
use sf_physics::script::{clamp, lerp};

use crate::audio_source::AudioSource;

const MENU_CUTOFF: f32 = 600.0;
const GAME_CUTOFF: f32 = 22_000.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Seconds {
    pub delta: f32,
    pub unscaled: f32,
}

pub struct MusicHandler {
    my_music: Vec<Song>,
    pub au: AudioSource,
    pub special_au: AudioSource,
    pub special_au2: AudioSource,
    pub cutoff_frequency: f32,
    current_song: usize,
    has_started: bool,
    fade_out_type: i32,
    is_playing_special: [bool; 2],
}

fn faded(volume: f32, by: f64) -> f32 {
    clamp((f64::from(volume) + by) as f32, 0.0, 1.0)
}

impl MusicHandler {
    pub fn awake(my_music: Vec<Song>, sources: [AudioSource; 3], cutoff: f32, random: &mut UnityRandom) -> Self {
        let [mut au, special_au, special_au2] = sources;
        au.clip = my_music.first().map(|song| song.sound.clone());
        let mut own = Self {
            my_music,
            au,
            special_au,
            special_au2,
            cutoff_frequency: cutoff,
            current_song: 0,
            has_started: false,
            fade_out_type: 0,
            is_playing_special: [false; 2],
        };
        own.randomize_array(random);
        own
    }

    fn randomize_array(&mut self, random: &mut UnityRandom) {
        for last in (2..self.my_music.len()).rev() {
            self.my_music.swap(last, random.range(1, last as i32) as usize);
        }
    }

    pub fn has_started(&self) -> bool {
        self.has_started
    }

    pub fn start_music(&mut self) {
        self.has_started = true;
        self.au.play();
    }

    pub fn update(&mut self, seconds: Seconds, is_quieted: bool, random: &mut UnityRandom) {
        const PER_SECOND: f32 = 15.0;
        if !self.has_started {
            return;
        }
        self.special_song_update(seconds.delta);
        if !self.au.is_playing {
            self.play_next(random);
        }
        let wanted = if is_quieted { MENU_CUTOFF } else { GAME_CUTOFF };
        self.cutoff_frequency = lerp(self.cutoff_frequency, wanted, seconds.unscaled * PER_SECOND);
    }

    pub fn fade_out_volume(&mut self, unscaled_seconds: f32) -> bool {
        const PER_SECOND: f64 = 10.0;
        let sources = [&mut self.special_au, &mut self.special_au2, &mut self.au];
        sources.into_iter().fold(true, |is_silent, source| {
            source.set_volume(faded(source.volume(), -f64::from(unscaled_seconds) * PER_SECOND));
            is_silent & (source.volume() == 0.0)
        })
    }

    fn special_song_update(&mut self, seconds: f32) {
        const PITCH_PER_SECOND: f64 = 0.5;
        let by = f64::from(seconds);
        for (source, is_playing) in
            [&mut self.special_au, &mut self.special_au2].into_iter().zip(self.is_playing_special)
        {
            source.set_volume(faded(source.volume(), if is_playing { by } else { -by }));
        }
        if self.is_playing_special.contains(&true) {
            if self.fade_out_type == 0 {
                self.au.pitch = faded(self.au.pitch, -by * PITCH_PER_SECOND);
            }
        } else if self.au.pitch < 1.0 {
            self.au.pitch = faded(self.au.pitch, by * PITCH_PER_SECOND);
        }
    }

    fn play_next(&mut self, random: &mut UnityRandom) {
        self.current_song += 1;
        if self.current_song >= self.my_music.len() {
            self.current_song = 0;
            self.randomize_array(random);
        }
        let Some(song) = self.my_music.get(self.current_song) else { return };
        self.au.clip = Some(song.sound.clone());
        self.au.set_volume(song.volume);
        self.au.play();
    }

    pub fn play_special_song(&mut self, clip: SoundId, fade_type: i32, audio_source: usize) {
        self.fade_out_type = fade_type;
        let source = match audio_source {
            0 => &mut self.special_au,
            1 => &mut self.special_au2,
            _ => return,
        };
        source.clip = Some(clip);
        source.play();
        self.is_playing_special = [audio_source == 0, audio_source == 1];
    }

    pub fn stop_playing_special_song(&mut self) {
        self.is_playing_special = [false; 2];
    }
}
