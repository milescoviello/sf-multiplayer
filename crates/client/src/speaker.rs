use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use sf_maps::sound::{MapSounds, SoundId, Sounds};

use crate::mixer::{Mixer, Origin, Voice, Volumes};
use crate::music::Music;
use crate::noises::{Hum, Noises, Sounding};

const TICK: Duration = Duration::from_millis(20);
const SOUND_OF_THE_BOSS_WEAPON: f32 = 0.6;

enum Order {
    EnterLevel(u32),
    BossWeaponIsGone { level: u32 },
    MusicState { in_menu: bool, paused: bool, pace: f32 },
    Make(Sounding),
    Hum(Vec<Hum>),
    Volumes(Volumes),
}

pub struct Speaker {
    orders: Sender<Order>,
    _stream: cpal::Stream,
    last_music_state: Mutex<(bool, bool, f32)>,
}

fn stream(mixer: Arc<Mutex<Mixer>>) -> Result<cpal::Stream, Box<dyn Error>> {
    let device = cpal::default_host().default_output_device().ok_or("no sound device")?;
    let config = device.default_output_config()?.config();
    let (channels, rate) = (usize::from(config.channels), config.sample_rate);
    let mut both = Vec::new();
    let fill = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
        both.resize(out.len() / channels, [0.0; 2]);
        mixer.lock().unwrap_or_else(PoisonError::into_inner).fill(&mut both, rate);
        for (frame, [left, right]) in out.chunks_exact_mut(channels).zip(&both) {
            frame.fill(0.0);
            if let [only] = frame {
                *only = (left + right) / 2.0;
            } else {
                frame[..2].copy_from_slice(&[*left, *right]);
            }
        }
    };
    let stream = device.build_output_stream(config, fill, |error| eprintln!("sound: {error}"), None)?;
    stream.play()?;
    Ok(stream)
}

fn play(data: &Path, mixer: &Mutex<Mixer>, orders: &Receiver<Order>) -> sf_maps::Result<()> {
    let sounds = Sounds::open(data)?;
    let songs = sounds.songs()?;
    let mut music = Music::new(songs.iter().map(|song| song.volume).collect(), fastrand::u64(..));
    let mut noises = Noises::new(sounds.fighter()?);
    let mut map_sounds = MapSounds::default();
    let mut music_state = (true, false, 1.0);
    let mut last = Instant::now();
    mixer.lock().unwrap_or_else(PoisonError::into_inner).set_buses(sounds.buses()?);
    let held = || mixer.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(song) = songs.first() {
        let song = Arc::new(sounds.load(&song.sound)?);
        music.start_music(&mut held(), song);
    }
    loop {
        match orders.recv_timeout(TICK) {
            Ok(Order::Make(sounding)) => {
                let (voices, tone) = (noises.voices(sounding, &sounds, &map_sounds)?, Noises::tone(sounding.noise));
                let mut mixer = held();
                mixer.voices.extend(voices);
                mixer.tones.extend(sounding.by.map(Origin::Player).zip(tone));
            }
            Ok(Order::Hum(hums)) => {
                let is_known = |hum: &&Hum| !held().tones.contains_key(&hum.origin);
                let new: Vec<&Hum> = hums.iter().filter(is_known).collect();
                let new = new.into_iter().map(|hum| noises.hums(hum, &sounds)).collect::<Result<Vec<_>, _>>()?;
                let mut mixer = held();
                mixer.voices.extend(new);
                mixer.silence(|origin| {
                    matches!(origin, Origin::Thing(..)) && !hums.iter().any(|hum| hum.origin == *origin)
                });
                mixer.tones.extend(hums.iter().map(|hum| (hum.origin, hum.tone)));
            }
            Ok(Order::Volumes(volumes)) => {
                let mut mixer = held();
                mixer.set_volumes(volumes);
            }
            Ok(Order::EnterLevel(level)) => {
                map_sounds = sounds.map_sounds(level)?;
                let song = sounds.song_of_level(level)?.map(|song| sounds.load(&song)).transpose()?;
                if let Some(song) = song {
                    music.play_special(&mut held(), Arc::new(song), 0, 0);
                } else {
                    music.stop_playing_special_song();
                }
            }
            Ok(Order::BossWeaponIsGone { level }) => {
                let load = |sound: Option<SoundId>| sound.map(|sound| sounds.load(&sound).map(Arc::new)).transpose();
                let [song, sound] = sounds.song_and_sound_of_the_boss_weapon(level)?.map(load);
                let (song, sound) = (song?, sound?);
                let mut mixer = held();
                if let Some(song) = song {
                    music.play_special(&mut mixer, song, 0, 1);
                }
                let sound = sound.map(|sound| Voice::new(sound, SOUND_OF_THE_BOSS_WEAPON).from_the_special_song());
                mixer.voices.extend(sound);
            }
            Ok(Order::MusicState { in_menu, paused, pace }) => music_state = (in_menu, paused, pace),
            Err(RecvTimeoutError::Timeout) => {
                noises.load_next(&sounds, &map_sounds)?;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let elapsed = last.elapsed().as_secs_f32();
        noises.step(elapsed);
        let wanted = music.wants(&held());
        if let Some(index) = wanted {
            let song = Arc::new(sounds.load(&songs[index].sound)?);
            music.play_next(&mut held(), song);
        }
        let (in_menu, paused, pace) = music_state;
        music.update(&mut held(), elapsed * pace, elapsed, in_menu, paused);
        last = Instant::now();
    }
}

impl Speaker {
    pub fn new(game_data: PathBuf) -> Result<Self, Box<dyn Error>> {
        let mixer = Arc::new(Mutex::new(Mixer::default()));
        let stream = stream(mixer.clone())?;
        let (orders, received) = channel();
        std::thread::Builder::new().name("sound".into()).spawn(move || {
            if let Err(error) = play(&game_data, &mixer, &received) {
                eprintln!("the sound stops: {error}");
            }
        })?;
        Ok(Self { orders, _stream: stream, last_music_state: Mutex::new((true, false, 1.0)) })
    }

    fn order(&self, order: Order) {
        let _ = self.orders.send(order);
    }

    pub fn set_volumes(&self, volumes: Volumes) {
        self.order(Order::Volumes(volumes));
    }

    pub fn enter_level(&self, level: u32) {
        self.order(Order::EnterLevel(level));
    }

    pub fn boss_weapon_is_gone(&self, level: u32) {
        self.order(Order::BossWeaponIsGone { level });
    }

    pub fn music_state(&self, in_menu: bool, paused: bool, pace: f32) {
        let state = (in_menu, paused, pace);
        let mut last = self.last_music_state.lock().unwrap_or_else(PoisonError::into_inner);
        if *last == state {
            return;
        }
        *last = state;
        self.order(Order::MusicState { in_menu, paused, pace });
    }

    pub fn make(&self, sounding: Sounding) {
        self.order(Order::Make(sounding));
    }

    pub fn hum(&self, hums: Vec<Hum>) {
        self.order(Order::Hum(hums));
    }
}
