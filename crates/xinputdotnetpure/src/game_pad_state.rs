use crate::{GamePadButtons, GamePadDPad, GamePadThumbSticks, GamePadTriggers, StickValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonsConstants {
    DPadUp = 1,
    DPadDown = 2,
    DPadLeft = 4,
    DPadRight = 8,
    Start = 0x10,
    Back = 0x20,
    LeftThumb = 0x40,
    RightThumb = 0x80,
    LeftShoulder = 0x100,
    RightShoulder = 0x200,
    A = 0x1000,
    B = 0x2000,
    X = 0x4000,
    Y = 0x8000,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GamePad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RawState {
    pub packet_number: u32,
    pub gamepad: GamePad,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamePadState {
    pub is_connected: bool,
    pub packet_number: u32,
    pub buttons: GamePadButtons,
    pub d_pad: GamePadDPad,
    pub thumb_sticks: GamePadThumbSticks,
    pub triggers: GamePadTriggers,
}

impl GamePadState {
    pub fn new(is_connected: bool, raw_state: RawState) -> Self {
        let RawState { packet_number, gamepad } = if is_connected { raw_state } else { RawState::default() };
        let stick = |x: i16, y: i16| StickValue { x: f32::from(x) / 32767.0, y: f32::from(y) / 32767.0 };
        Self {
            is_connected,
            packet_number,
            buttons: GamePadButtons::new(gamepad.buttons),
            d_pad: GamePadDPad::new(gamepad.buttons),
            thumb_sticks: GamePadThumbSticks {
                left: stick(gamepad.thumb_lx, gamepad.thumb_ly),
                right: stick(gamepad.thumb_rx, gamepad.thumb_ry),
            },
            triggers: GamePadTriggers {
                left: f32::from(gamepad.left_trigger) / 255.0,
                right: f32::from(gamepad.right_trigger) / 255.0,
            },
        }
    }
}
