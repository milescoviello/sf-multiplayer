use crate::utility::{absolute_is_over_threshold, approximately, is_not_zero};

#[derive(Clone, Copy, Debug, Default)]
pub struct InputControlState {
    pub state: bool,
    pub value: f32,
    pub raw_value: f32,
}

impl InputControlState {
    pub fn set(&mut self, value: f32) {
        self.value = value;
        self.state = is_not_zero(value);
    }

    pub fn set_value(&mut self, value: f32, threshold: f32) {
        self.value = value;
        self.state = absolute_is_over_threshold(value, threshold);
    }

    pub fn set_state(&mut self, state: bool) {
        let value = if state { 1.0 } else { 0.0 };
        *self = Self { state, value, raw_value: value };
    }

    pub fn is_the_same_as(self, other: Self) -> bool {
        self.state == other.state && approximately(self.value, other.value)
    }
}
