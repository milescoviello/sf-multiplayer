use crate::InputControlType::{
    DPadDown, DPadLeft, DPadRight, DPadUp, LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger,
};
use crate::{InputControlSource, InputControlType, InputRange};

#[derive(Clone, Debug, PartialEq)]
pub struct InputControlMapping {
    pub handle: &'static str,
    pub source: InputControlSource,
    pub target: InputControlType,
    pub invert: bool,
    pub scale: f32,
    pub raw: bool,
    pub passive: bool,
    pub ignore_initial_zero_value: bool,
    pub sensitivity: f32,
    pub lower_dead_zone: f32,
    pub upper_dead_zone: f32,
    pub source_range: InputRange,
    pub target_range: InputRange,
}

pub(crate) fn mapping(
    handle: &'static str,
    target: InputControlType,
    source: InputControlSource,
) -> InputControlMapping {
    InputControlMapping {
        handle,
        source,
        target,
        invert: false,
        scale: 1.0,
        raw: false,
        passive: false,
        ignore_initial_zero_value: false,
        sensitivity: 1.0,
        lower_dead_zone: 0.0,
        upper_dead_zone: 1.0,
        source_range: InputRange::MINUS_ONE_TO_ONE,
        target_range: InputRange::MINUS_ONE_TO_ONE,
    }
}

impl InputControlMapping {
    pub fn map_value(&self, value: f32) -> f32 {
        let value = if self.raw {
            let value = value * self.scale;
            if self.source_range.excludes(value) { 0.0 } else { value }
        } else {
            InputRange::remap((value * self.scale).clamp(-1.0, 1.0), &self.source_range, &self.target_range)
        };
        if self.invert { -value } else { value }
    }

    pub(crate) fn ranges(self, source_range: InputRange, target_range: InputRange) -> Self {
        Self { source_range, target_range, ..self }
    }

    pub(crate) fn inverted(self) -> Self {
        Self { invert: true, ..self }
    }

    pub(crate) fn raw(self) -> Self {
        Self { raw: true, ..self }
    }

    pub(crate) fn passive(self) -> Self {
        Self { passive: true, ..self }
    }

    pub(crate) fn ignoring_the_first_zero(self) -> Self {
        Self { ignore_initial_zero_value: true, ..self }
    }
}

fn toward_minus(handle: &'static str, target: InputControlType, analog: InputControlSource) -> InputControlMapping {
    mapping(handle, target, analog).ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE)
}

fn toward_plus(handle: &'static str, target: InputControlType, analog: InputControlSource) -> InputControlMapping {
    mapping(handle, target, analog).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE)
}

fn trigger(handle: &'static str, target: InputControlType, analog: InputControlSource) -> InputControlMapping {
    let whole = mapping(handle, target, analog).ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE);
    whole.ignoring_the_first_zero()
}

pub(crate) fn left_stick_left_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_minus("Left Stick Left", LeftStickLeft, analog)
}

pub(crate) fn left_stick_right_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_plus("Left Stick Right", LeftStickRight, analog)
}

pub(crate) fn left_stick_up_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_minus("Left Stick Up", LeftStickUp, analog)
}

pub(crate) fn left_stick_down_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_plus("Left Stick Down", LeftStickDown, analog)
}

pub(crate) fn left_stick_up_mapping2(analog: InputControlSource) -> InputControlMapping {
    toward_plus("Left Stick Up", LeftStickUp, analog)
}

pub(crate) fn left_stick_down_mapping2(analog: InputControlSource) -> InputControlMapping {
    toward_minus("Left Stick Down", LeftStickDown, analog)
}

pub(crate) fn right_stick_left_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_minus("Right Stick Left", RightStickLeft, analog)
}

pub(crate) fn right_stick_right_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_plus("Right Stick Right", RightStickRight, analog)
}

pub(crate) fn right_stick_up_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_minus("Right Stick Up", RightStickUp, analog)
}

pub(crate) fn right_stick_down_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_plus("Right Stick Down", RightStickDown, analog)
}

pub(crate) fn right_stick_up_mapping2(analog: InputControlSource) -> InputControlMapping {
    toward_plus("Right Stick Up", RightStickUp, analog)
}

pub(crate) fn right_stick_down_mapping2(analog: InputControlSource) -> InputControlMapping {
    toward_minus("Right Stick Down", RightStickDown, analog)
}

pub(crate) fn left_trigger_mapping(analog: InputControlSource) -> InputControlMapping {
    trigger("Left Trigger", LeftTrigger, analog)
}

pub(crate) fn right_trigger_mapping(analog: InputControlSource) -> InputControlMapping {
    trigger("Right Trigger", RightTrigger, analog)
}

pub(crate) fn d_pad_left_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_minus("DPad Left", DPadLeft, analog)
}

pub(crate) fn d_pad_right_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_plus("DPad Right", DPadRight, analog)
}

pub(crate) fn d_pad_up_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_minus("DPad Up", DPadUp, analog)
}

pub(crate) fn d_pad_down_mapping(analog: InputControlSource) -> InputControlMapping {
    toward_plus("DPad Down", DPadDown, analog)
}

pub(crate) fn d_pad_up_mapping2(analog: InputControlSource) -> InputControlMapping {
    toward_plus("DPad Up", DPadUp, analog)
}

pub(crate) fn d_pad_down_mapping2(analog: InputControlSource) -> InputControlMapping {
    toward_minus("DPad Down", DPadDown, analog)
}
