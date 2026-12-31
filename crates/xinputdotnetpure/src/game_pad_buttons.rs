use crate::ButtonsConstants;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonState {
    #[default]
    Pressed,
    Released,
}

impl ButtonState {
    fn of(buttons: u16, button: ButtonsConstants) -> Self {
        if buttons & button as u16 == 0 { Self::Released } else { Self::Pressed }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GamePadButtons {
    pub start: ButtonState,
    pub back: ButtonState,
    pub left_stick: ButtonState,
    pub right_stick: ButtonState,
    pub left_shoulder: ButtonState,
    pub right_shoulder: ButtonState,
    pub a: ButtonState,
    pub b: ButtonState,
    pub x: ButtonState,
    pub y: ButtonState,
}

impl GamePadButtons {
    pub(crate) fn new(buttons: u16) -> Self {
        let state = |button| ButtonState::of(buttons, button);
        Self {
            start: state(ButtonsConstants::Start),
            back: state(ButtonsConstants::Back),
            left_stick: state(ButtonsConstants::LeftThumb),
            right_stick: state(ButtonsConstants::RightThumb),
            left_shoulder: state(ButtonsConstants::LeftShoulder),
            right_shoulder: state(ButtonsConstants::RightShoulder),
            a: state(ButtonsConstants::A),
            b: state(ButtonsConstants::B),
            x: state(ButtonsConstants::X),
            y: state(ButtonsConstants::Y),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GamePadDPad {
    pub up: ButtonState,
    pub down: ButtonState,
    pub left: ButtonState,
    pub right: ButtonState,
}

impl GamePadDPad {
    pub(crate) fn new(buttons: u16) -> Self {
        let state = |button| ButtonState::of(buttons, button);
        Self {
            up: state(ButtonsConstants::DPadUp),
            down: state(ButtonsConstants::DPadDown),
            left: state(ButtonsConstants::DPadLeft),
            right: state(ButtonsConstants::DPadRight),
        }
    }
}
