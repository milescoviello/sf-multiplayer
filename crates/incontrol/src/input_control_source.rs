use crate::Input;
use crate::utility::is_not_zero;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCode {
    Escape = 27,
    Menu = 319,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputControlSource {
    UnityButton(usize),
    UnityAnalog(usize),
    UnityKeyCode(&'static [KeyCode]),
    UnityMouseButton(usize),
    UnityMouseAxis(&'static str),
    NativeButton(usize),
    NativeAnalog(usize),
}

impl InputControlSource {
    pub(crate) fn get_value(self, input: &impl Input, joystick_id: usize) -> f32 {
        match self {
            Self::UnityAnalog(index) => input.joystick_analog(joystick_id, index),
            Self::UnityMouseAxis(query) => input.axis_raw(query),
            _ if self.get_state(input, joystick_id) => 1.0,
            _ => 0.0,
        }
    }

    pub(crate) fn get_state(self, input: &impl Input, joystick_id: usize) -> bool {
        match self {
            Self::UnityButton(index) => input.joystick_button(joystick_id, index),
            Self::UnityKeyCode(keys) => keys.iter().any(|key| input.key(*key)),
            Self::UnityMouseButton(button) => input.mouse_button(button),
            Self::UnityAnalog(_) | Self::UnityMouseAxis(_) => is_not_zero(self.get_value(input, joystick_id)),
            Self::NativeButton(_) | Self::NativeAnalog(_) => false,
        }
    }
}
