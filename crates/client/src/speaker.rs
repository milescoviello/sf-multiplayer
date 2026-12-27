use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use sf_maps::sound::Sounds;

use crate::mixer::Mixer;
use crate::music::Music;
use crate::noises::{Noise, Noises};

const TICK: Duration = Duration::from_millis(20);

enum Order {
    EnterLevel(u32),
    Make(Noise),
}

pub struct Speaker {
    orders: Sender<Order>,
    _stream: cpal::Stream,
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
    let mut last = Instant::now();
    let held = || mixer.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        match orders.recv_timeout(TICK) {
            Ok(Order::Make(noise)) => {
                let voices = noises.voices(noise, &sounds)?;
                held().effects.extend(voices);
            }
            Ok(Order::EnterLevel(level)) => {
                let song = sounds.song_of_level(level)?.map(|song| sounds.load(&song)).transpose()?;
                music.play_special(&mut held(), song.map(Arc::new));
            }
            Err(RecvTimeoutError::Timeout) => {
                noises.load_next(&sounds)?;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let wanted = music.wants(&held());
        if let Some(index) = wanted {
            let song = Arc::new(sounds.load(&songs[index].sound)?);
            music.start(&mut held(), song);
        }
        music.step(&mut held(), last.elapsed().as_secs_f32());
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
        Ok(Self { orders, _stream: stream })
    }

    fn order(&self, order: Order) {
        // The thread has said why when it ended, and a match goes on without sound.
        let _ = self.orders.send(order);
    }

    pub fn enter_level(&self, level: u32) {
        self.order(Order::EnterLevel(level));
    }

    pub fn make(&self, noise: Noise) {
        self.order(Order::Make(noise));
    }
}
