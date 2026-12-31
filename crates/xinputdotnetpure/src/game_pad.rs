use crate::{GamePadState, RawState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerIndex {
    One,
    Two,
    Three,
    Four,
}

impl PlayerIndex {
    pub const ALL: [Self; 4] = [Self::One, Self::Two, Self::Three, Self::Four];
}

pub trait Imports: std::fmt::Debug + Send + Sync {
    fn x_input_game_pad_get_state(&self, player_index: u32) -> (u32, RawState);
    fn x_input_game_pad_set_state(&self, player_index: u32, left_motor: f32, right_motor: f32);
}

pub fn get_state(player_index: PlayerIndex, imports: &dyn Imports) -> GamePadState {
    let (error, raw_state) = imports.x_input_game_pad_get_state(player_index as u32);
    GamePadState::new(error == 0, raw_state)
}

pub fn set_vibration(player_index: PlayerIndex, left_motor: f32, right_motor: f32, imports: &dyn Imports) {
    imports.x_input_game_pad_set_state(player_index as u32, left_motor, right_motor);
}
