use std::sync::{Mutex, PoisonError};

use crate::{Imports, RawState};

#[derive(Clone, Copy, Debug, Default)]
struct Pad {
    state: Option<RawState>,
    motors: [f32; 2],
}

#[derive(Debug, Default)]
pub struct PluggedIn(Mutex<[Pad; 4]>);

impl PluggedIn {
    fn with<T>(&self, pad: usize, act: impl FnOnce(&mut Pad) -> T) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_mut(pad).map(act)
    }

    pub fn set_all(&self, states: impl IntoIterator<Item = RawState>) {
        let mut states = states.into_iter();
        for pad in 0..4 {
            self.set(pad, states.next());
        }
    }

    pub fn set(&self, pad: usize, state: Option<RawState>) {
        self.with(pad, |own| own.state = state);
    }

    pub fn motors(&self, pad: usize) -> [f32; 2] {
        self.with(pad, |own| own.motors).unwrap_or_default()
    }
}

impl Imports for PluggedIn {
    fn x_input_game_pad_get_state(&self, player_index: u32) -> (u32, RawState) {
        const SUCCESS: u32 = 0;
        const DEVICE_NOT_CONNECTED: u32 = 1167;
        match self.with(player_index as usize, |own| own.state).flatten() {
            Some(state) => (SUCCESS, state),
            None => (DEVICE_NOT_CONNECTED, RawState::default()),
        }
    }

    fn x_input_game_pad_set_state(&self, player_index: u32, left_motor: f32, right_motor: f32) {
        self.with(player_index as usize, |own| own.motors = [left_motor, right_motor]);
    }
}
