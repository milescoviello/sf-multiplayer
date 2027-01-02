use std::cell::Cell;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use sf_maps::Curve;
use sf_maps::sound::{Music, SoundId, Sounds};

use crate::mixer::{Mixer, MusicNow, Origin, Voice};
use crate::noises::{Hum, Noises, SoundOfAThing, Sounding};

const TICK: Duration = Duration::from_millis(20);

enum Order {
    Make(Sounding),
    Play(Vec<SoundOfAThing>),
    Hum(Vec<Hum>),
    PlaySong { source: usize, song: SoundId },
    Music(MusicNow),
    Prepare(Vec<SoundId>),
    Pause(bool),
}

pub struct Speaker {
    orders: Sender<Order>,
    _stream: cpal::Stream,
    music: Receiver<(Music, Curve)>,
    songs_over: Arc<AtomicU64>,
    songs_begun: Cell<u64>,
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

fn play(
    game_data: &Path,
    mixer: &Mutex<Mixer>,
    (orders, started): (&Receiver<Order>, &Sender<(Music, Curve)>),
    songs_over: &AtomicU64,
) -> sf_maps::Result<()> {
    let sounds = &Sounds::open(game_data)?;
    let (music, buses) = (sounds.music()?, sounds.buses()?);
    let loops = music.sources.map(|source| source.loops);
    let _ = started.send((music, buses.decibels_of_an_option.clone()));
    let mut noises = Noises::new(sounds.fighter()?);
    let mut songs_begun = 0;
    let held = || mixer.lock().unwrap_or_else(PoisonError::into_inner);
    held().buses = buses;
    loop {
        match orders.recv_timeout(TICK) {
            Ok(Order::Make(sounding)) => {
                let (voices, tone) = (noises.voices(sounding, sounds)?, Noises::tone(sounding.noise));
                let mut mixer = held();
                mixer.voices.extend(voices);
                mixer.tones.extend(sounding.by.map(Origin::Player).zip(tone));
            }
            Ok(Order::Play(one_shots)) => {
                let voices = one_shots.iter().map(|own| noises.voice_of(own, sounds)).collect::<Result<Vec<_>, _>>()?;
                held().voices.extend(voices);
            }
            Ok(Order::Hum(hums)) => {
                let is_known = |hum: &&Hum| !held().tones.contains_key(&hum.origin);
                let new: Vec<&Hum> = hums.iter().filter(is_known).collect();
                let new = new.into_iter().map(|hum| noises.hums(hum, sounds)).collect::<Result<Vec<_>, _>>()?;
                let mut mixer = held();
                mixer.voices.extend(new.into_iter().flatten());
                mixer.silence(|origin| {
                    matches!(origin, Origin::Thing(..)) && !hums.iter().any(|hum| hum.origin == *origin)
                });
                mixer.tones.extend(hums.iter().map(|hum| (hum.origin, hum.tone)));
            }
            Ok(Order::PlaySong { source, song }) => {
                let voice = Voice::new(noises.load(&song, sounds)?, 1.0);
                songs_begun += u64::from(source == 0);
                held().songs[source] = Some(if loops[source] { voice.repeating() } else { voice });
            }
            Ok(Order::Music(now)) => held().follow(&now),
            Ok(Order::Pause(does)) => held().is_paused = does,
            Ok(Order::Prepare(soon)) => noises.prepare(soon),
            Err(RecvTimeoutError::Timeout) => {
                noises.load_next(sounds)?;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if held().songs[0].as_ref().is_some_and(Voice::is_over) {
            songs_over.store(songs_begun, Ordering::Relaxed);
        }
    }
}

impl Speaker {
    pub fn new(game_data: PathBuf) -> Result<Self, Box<dyn Error>> {
        let mixer = Arc::new(Mutex::new(Mixer::default()));
        let stream = stream(mixer.clone())?;
        let songs_over = Arc::new(AtomicU64::new(0));
        let (orders, received) = channel();
        let (started, music) = channel();
        let over = songs_over.clone();
        std::thread::Builder::new().name("sound".into()).spawn(move || {
            if let Err(error) = play(&game_data, &mixer, (&received, &started), &over) {
                eprintln!("the sound stops: {error}");
            }
        })?;
        Ok(Self { orders, _stream: stream, music, songs_over, songs_begun: Cell::new(0) })
    }

    fn order(&self, order: Order) {
        let _ = self.orders.send(order);
    }

    pub fn take_the_music(&self) -> Option<(Music, Curve)> {
        self.music.try_recv().ok()
    }

    pub fn is_the_song_over(&self) -> bool {
        self.songs_begun.get() > 0 && self.songs_over.load(Ordering::Relaxed) == self.songs_begun.get()
    }

    pub fn play_song(&self, source: usize, song: SoundId) {
        self.songs_begun.set(self.songs_begun.get() + u64::from(source == 0));
        self.order(Order::PlaySong { source, song });
    }

    pub fn follow_the_music(&self, now: MusicNow) {
        self.order(Order::Music(now));
    }

    pub fn prepare(&self, soon: Vec<SoundId>) {
        self.order(Order::Prepare(soon));
    }

    pub fn make(&self, sounding: Sounding) {
        self.order(Order::Make(sounding));
    }

    pub fn play(&self, one_shots: Vec<SoundOfAThing>) {
        if !one_shots.is_empty() {
            self.order(Order::Play(one_shots));
        }
    }

    pub fn pause(&self, does: bool) {
        self.order(Order::Pause(does));
    }

    pub fn hum(&self, hums: Vec<Hum>) {
        self.order(Order::Hum(hums));
    }
}
