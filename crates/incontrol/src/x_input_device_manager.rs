use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use sf_xinputdotnetpure::{GamePadState, Imports, PlayerIndex, get_state};

use crate::ring_buffer::RingBuffer;
use crate::{AttachedDevices, InputManagerOptions, Platform, XInputDevice};

pub(crate) const HIDDEN_PROFILES: [&str; 7] = [
    "InControl.Xbox360WinProfile",
    "InControl.XboxOneWinProfile",
    "InControl.XboxOneWin10Profile",
    "InControl.XboxOneWin10AEProfile",
    "InControl.LogitechF310ModeXWinProfile",
    "InControl.LogitechF510ModeXWinProfile",
    "InControl.LogitechF710ModeXWinProfile",
];

#[derive(Debug)]
pub(crate) struct GamePads {
    imports: Arc<dyn Imports>,
    states: [Mutex<RingBuffer<GamePadState>>; 4],
}

impl GamePads {
    fn ask(&self) {
        for (player_index, states) in PlayerIndex::ALL.into_iter().zip(&self.states) {
            let state = get_state(player_index, &*self.imports);
            states.lock().unwrap_or_else(PoisonError::into_inner).enqueue(state);
        }
    }

    pub(crate) fn get_state(&self, player_index: PlayerIndex) -> GamePadState {
        self.states[player_index as usize].lock().unwrap_or_else(PoisonError::into_inner).dequeue()
    }

    pub(crate) fn imports(&self) -> &dyn Imports {
        &*self.imports
    }
}

#[derive(Debug)]
pub(crate) struct Worker {
    stop: Sender<()>,
    thread: JoinHandle<()>,
}

fn work(game_pads: &GamePads, time_step: Duration, stopped: &Receiver<()>) {
    loop {
        game_pads.ask();
        if stopped.recv_timeout(time_step) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

#[derive(Debug)]
pub struct XInputDeviceManager {
    pub(crate) devices: [XInputDevice; 4],
    device_connected: [bool; 4],
    game_pads: Arc<GamePads>,
    pub(crate) time_step: Duration,
    pub(crate) worker: Option<Worker>,
}

impl XInputDeviceManager {
    pub(crate) fn new(options: &InputManagerOptions, fixed_delta_time: f32, imports: Arc<dyn Imports>) -> Self {
        let seconds = match options.x_input_update_rate {
            0 => f64::from(fixed_delta_time),
            rate => 1.0 / f64::from(rate),
        };
        let milliseconds = ((seconds * 1000.0) as f32).floor() as u64;
        let size = options.x_input_buffer_size.max(1) as usize;
        let states = std::array::from_fn(|_| Mutex::new(RingBuffer::new(size)));
        let game_pads = Arc::new(GamePads { imports, states });
        let mut own = Self {
            devices: PlayerIndex::ALL.map(|player_index| XInputDevice::new(player_index, Arc::clone(&game_pads))),
            device_connected: [false; 4],
            game_pads,
            time_step: Duration::from_millis(milliseconds),
            worker: None,
        };
        own.start_worker();
        own
    }

    pub fn start_worker(&mut self) {
        if self.worker.is_none() {
            let (stop, stopped) = channel();
            let (game_pads, time_step) = (Arc::clone(&self.game_pads), self.time_step);
            let thread = std::thread::spawn(move || work(&game_pads, time_step, &stopped));
            self.worker = Some(Worker { stop, thread });
        }
    }

    pub fn stop_worker(&mut self) {
        if let Some(Worker { stop, thread }) = self.worker.take() {
            drop(stop);
            thread.join().expect("asking the controllers does not fail");
        }
    }

    pub fn get_state(&self, player_index: PlayerIndex) -> GamePadState {
        self.game_pads.get_state(player_index)
    }

    pub fn ask(&self) {
        self.game_pads.ask();
    }

    pub fn destroy(&mut self) {
        self.stop_worker();
    }

    pub(crate) fn update(&mut self, attached: &mut AttachedDevices) {
        for (own, connected) in self.devices.iter_mut().zip(&mut self.device_connected) {
            if !own.is_connected() {
                own.get_state();
            }
            if own.is_connected() != *connected {
                *connected = own.is_connected();
                if *connected {
                    attached.attach_device(&mut own.device);
                } else {
                    attached.detach_device(&mut own.device);
                    own.vibrate(0.0, 0.0);
                }
            }
        }
    }

    pub(crate) fn check_platform_support(
        platform: &Platform,
        imports: Option<&dyn Imports>,
        errors: &mut Vec<String>,
    ) -> bool {
        if !platform.is("Windows") {
            return false;
        }
        let Some(imports) = imports else {
            errors.push("XInputInterface64.dll could not be found or is missing a dependency.".into());
            return false;
        };
        get_state(PlayerIndex::One, imports);
        true
    }
}
