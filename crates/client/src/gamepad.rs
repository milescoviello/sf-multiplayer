use gilrs::{Axis, Button, Gamepad};
use sf_xinputdotnetpure::{ButtonsConstants, GamePad, RawState};

const ACTION1: Button = Button::South;
const ACTION3: Button = Button::North;
const ACTION4: Button = Button::West;

fn trigger_axis(value: f32) -> f32 {
    f32::midpoint(value, 1.0)
}

fn axis_value(gamepad: &Gamepad, axis: Axis) -> f32 {
    gamepad.axis_data(axis).map_or(0.0, gilrs::ev::state::AxisData::value)
}

fn button_value(gamepad: &Gamepad, button: Button) -> f32 {
    let digital = gamepad.button_data(button).map_or(0.0, gilrs::ev::state::ButtonData::value);
    let analog = match button {
        Button::LeftTrigger2 => gamepad.axis_data(Axis::LeftZ).map_or(0.0, |data| trigger_axis(data.value())),
        Button::RightTrigger2 => gamepad.axis_data(Axis::RightZ).map_or(0.0, |data| trigger_axis(data.value())),
        Button::DPadLeft => (-axis_value(gamepad, Axis::DPadX)).max(0.0),
        Button::DPadRight => axis_value(gamepad, Axis::DPadX).max(0.0),
        Button::DPadUp => axis_value(gamepad, Axis::DPadY).max(0.0),
        Button::DPadDown => (-axis_value(gamepad, Axis::DPadY)).max(0.0),
        _ => 0.0,
    };
    digital.max(analog)
}

pub(crate) fn raw_state_of(gamepad: &Gamepad) -> RawState {
    const PRESSED: f32 = 0.5;
    const BUTTONS: [(Button, ButtonsConstants); 14] = [
        (Button::DPadUp, ButtonsConstants::DPadUp),
        (Button::DPadDown, ButtonsConstants::DPadDown),
        (Button::DPadLeft, ButtonsConstants::DPadLeft),
        (Button::DPadRight, ButtonsConstants::DPadRight),
        (Button::Start, ButtonsConstants::Start),
        (Button::Select, ButtonsConstants::Back),
        (Button::LeftThumb, ButtonsConstants::LeftThumb),
        (Button::RightThumb, ButtonsConstants::RightThumb),
        (Button::LeftTrigger, ButtonsConstants::LeftShoulder),
        (Button::RightTrigger, ButtonsConstants::RightShoulder),
        (ACTION1, ButtonsConstants::A),
        (Button::East, ButtonsConstants::B),
        (ACTION3, ButtonsConstants::X),
        (ACTION4, ButtonsConstants::Y),
    ];
    let pressed = BUTTONS.iter().filter(|(button, _)| button_value(gamepad, *button) > PRESSED);
    let trigger = |button: Button| (button_value(gamepad, button) * f32::from(u8::MAX)) as u8;
    let thumb = |axis: Axis| (axis_value(gamepad, axis) * f32::from(i16::MAX)) as i16;
    let gamepad = GamePad {
        buttons: pressed.fold(0, |all, (_, button)| all | *button as u16),
        left_trigger: trigger(Button::LeftTrigger2),
        right_trigger: trigger(Button::RightTrigger2),
        thumb_lx: thumb(Axis::LeftStickX),
        thumb_ly: thumb(Axis::LeftStickY),
        thumb_rx: thumb(Axis::RightStickX),
        thumb_ry: thumb(Axis::RightStickY),
    };
    RawState { packet_number: 0, gamepad }
}

#[cfg(test)]
mod tests {
    use super::trigger_axis;

    #[test]
    fn a_trigger_that_is_an_axis_begins_at_its_end() {
        assert_eq!([-1.0, 0.0, 1.0].map(trigger_axis), [0.0, 0.5, 1.0]);
    }
}
