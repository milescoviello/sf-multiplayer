use crate::analog_snapshot::RawControls;
use crate::utility::is_not_zero;
use crate::{GyroAxis, Input, KeyCode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputControlSource {
    UnityButton(usize),
    UnityAnalog(usize),
    UnityKeyCode(&'static [KeyCode]),
    UnityKeyCodeAxis { negative: KeyCode, positive: KeyCode },
    UnityKeyCodeCombo(&'static [KeyCode]),
    UnityMouseButton(usize),
    UnityMouseAxis(&'static str),
    UnityGyroAxis(GyroAxis),
    NativeButton(usize),
    NativeAnalog(usize),
}

impl InputControlSource {
    pub(crate) fn is_of_a_joystick(self) -> bool {
        matches!(self, Self::UnityButton(_) | Self::UnityAnalog(_))
    }

    pub(crate) fn get_value(self, input: &impl Input, controls: &impl RawControls) -> f32 {
        match self {
            Self::UnityAnalog(index) | Self::NativeAnalog(index) => controls.read_raw_analog_value(index),
            Self::UnityMouseAxis(query) => input.axis_raw(query),
            Self::UnityKeyCodeAxis { negative, positive } => {
                f32::from(i8::from(input.key(positive)) - i8::from(input.key(negative)))
            }
            Self::UnityGyroAxis(axis) => input.gyro().get_value(axis),
            _ if self.get_state(input, controls) => 1.0,
            _ => 0.0,
        }
    }

    pub(crate) fn get_state(self, input: &impl Input, controls: &impl RawControls) -> bool {
        match self {
            Self::UnityButton(index) | Self::NativeButton(index) => controls.read_raw_button_state(index),
            Self::UnityKeyCode(keys) => keys.iter().any(|key| input.key(*key)),
            Self::UnityKeyCodeCombo(keys) => keys.iter().all(|key| input.key(*key)),
            Self::UnityMouseButton(button) => input.mouse_button(button),
            _ => is_not_zero(self.get_value(input, controls)),
        }
    }
}
