use crate::Input;
use crate::utility::{mathf_max, mathf_min};

const SCALE: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mouse {
    #[default]
    None,
    LeftButton,
    RightButton,
    MiddleButton,
    NegativeX,
    PositiveX,
    NegativeY,
    PositiveY,
    PositiveScrollWheel,
    NegativeScrollWheel,
    Button4,
    Button5,
    Button6,
    Button7,
    Button8,
    Button9,
}

impl Mouse {
    pub const ALL: [Self; 16] = [
        Self::None,
        Self::LeftButton,
        Self::RightButton,
        Self::MiddleButton,
        Self::NegativeX,
        Self::PositiveX,
        Self::NegativeY,
        Self::PositiveY,
        Self::PositiveScrollWheel,
        Self::NegativeScrollWheel,
        Self::Button4,
        Self::Button5,
        Self::Button6,
        Self::Button7,
        Self::Button8,
        Self::Button9,
    ];

    fn button(self) -> Option<usize> {
        match self {
            Self::LeftButton | Self::RightButton | Self::MiddleButton => {
                Some(self as usize - Self::LeftButton as usize)
            }
            _ if self >= Self::Button4 => Some(self as usize - Self::Button4 as usize + 3),
            _ => None,
        }
    }

    pub fn button_is_pressed(self, input: &impl Input) -> bool {
        self.button().is_some_and(|button| input.mouse_button(button))
    }

    pub(crate) fn get_value(self, input: &impl Input) -> f32 {
        let below_zero = |axis_name| -mathf_min(input.axis_raw(axis_name) * SCALE, 0.0);
        let above_zero = |axis_name| mathf_max(0.0, input.axis_raw(axis_name) * SCALE);
        match self {
            Self::NegativeX => below_zero("mouse x"),
            Self::PositiveX => above_zero("mouse x"),
            Self::NegativeY => below_zero("mouse y"),
            Self::PositiveY => above_zero("mouse y"),
            Self::NegativeScrollWheel => below_zero("mouse z"),
            Self::PositiveScrollWheel => above_zero("mouse z"),
            _ if self.button_is_pressed(input) => 1.0,
            _ => 0.0,
        }
    }
}
