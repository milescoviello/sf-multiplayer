use crate::Vector2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamePadButton {
    DPadUp = 1,
    DPadDown = 2,
    DPadLeft = 4,
    DPadRight = 8,
    Start = 0x10,
    Back = 0x20,
    LeftStick = 0x40,
    RightStick = 0x80,
    LeftShoulder = 0x100,
    RightShoulder = 0x200,
    A = 0x1000,
    B = 0x2000,
    X = 0x4000,
    Y = 0x8000,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RawState {
    pub buttons: u16,
    pub triggers: [u8; 2],
    pub left_thumb: [i16; 2],
    pub right_thumb: [i16; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamePadState {
    pub is_connected: bool,
    buttons: u16,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub left_stick: Vector2,
    pub right_stick: Vector2,
}

impl GamePadState {
    pub fn new(raw_state: Option<RawState>) -> Self {
        let raw = raw_state.unwrap_or_default();
        let [left_trigger, right_trigger] = raw.triggers.map(|value| f32::from(value) / 255.0);
        let stick = |[x, y]: [i16; 2]| Vector2 { x: f32::from(x) / 32767.0, y: f32::from(y) / 32767.0 };
        Self {
            is_connected: raw_state.is_some(),
            buttons: raw.buttons,
            left_trigger,
            right_trigger,
            left_stick: stick(raw.left_thumb),
            right_stick: stick(raw.right_thumb),
        }
    }

    pub fn is_pressed(&self, button: GamePadButton) -> bool {
        self.buttons & button as u16 != 0
    }
}
