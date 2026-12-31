use std::collections::HashSet;

use gilrs::{Axis, Button, Gamepad as GilrsGamepad, Gilrs, GilrsBuilder};
use sf_xinputdotnetpure::{ButtonsConstants, GamePad, RawState};

const LOWER_DEAD_ZONE: f32 = 0.2;
const UPPER_DEAD_ZONE: f32 = 0.9;
const ACTION1: Button = Button::South;
const ACTION3: Button = Button::North;
const ACTION4: Button = Button::West;
const ACTION_BUTTONS: [Button; 6] =
    [ACTION1, ACTION3, ACTION4, Button::LeftTrigger, Button::LeftTrigger2, Button::RightTrigger2];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamepadInput {
    pub movement: [f32; 2],
    pub aim: [f32; 2],
    pub jump_pressed: bool,
    pub punch_pressed: bool,
    pub punch_held: bool,
    pub throw_pressed: bool,
    pub block_held: bool,
}

#[derive(Debug)]
pub struct Gamepad {
    gilrs: Gilrs,
    id: Option<gilrs::GamepadId>,
    previous: HashSet<Button>,
}

fn trigger_value(value: f32) -> f32 {
    if value < LOWER_DEAD_ZONE {
        0.0
    } else if value > UPPER_DEAD_ZONE {
        1.0
    } else {
        (value - LOWER_DEAD_ZONE) / (UPPER_DEAD_ZONE - LOWER_DEAD_ZONE)
    }
}

fn circular_dead_zone(x: f32, y: f32) -> [f32; 2] {
    let magnitude = x.hypot(y);
    if magnitude < LOWER_DEAD_ZONE {
        return [0.0; 2];
    }
    let scale = if magnitude > UPPER_DEAD_ZONE {
        1.0 / magnitude
    } else {
        (magnitude - LOWER_DEAD_ZONE) / (UPPER_DEAD_ZONE - LOWER_DEAD_ZONE) / magnitude
    };
    [x * scale, y * scale]
}

fn trigger_axis(value: f32) -> f32 {
    f32::midpoint(value, 1.0)
}

fn axis_value(gamepad: &GilrsGamepad, axis: Axis) -> f32 {
    gamepad.axis_data(axis).map_or(0.0, gilrs::ev::state::AxisData::value)
}

fn button_value(gamepad: &GilrsGamepad, button: Button) -> f32 {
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
    let value = digital.max(analog);
    match button {
        Button::LeftTrigger2 | Button::RightTrigger2 => trigger_value(value),
        _ => value,
    }
}

pub(crate) fn raw_state_of(gamepad: &GilrsGamepad) -> RawState {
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

fn open() -> Result<Gilrs, Box<gilrs::Error>> {
    GilrsBuilder::new().add_included_mappings(false).add_env_mappings(false).build().map_err(Box::new)
}

impl Gamepad {
    pub fn new() -> Result<Self, Box<gilrs::Error>> {
        Ok(Self { gilrs: open()?, id: None, previous: HashSet::new() })
    }

    pub fn on(id: gilrs::GamepadId) -> Result<Self, Box<gilrs::Error>> {
        Ok(Self { gilrs: open()?, id: Some(id), previous: HashSet::new() })
    }

    fn gamepad(&self) -> Option<GilrsGamepad<'_>> {
        match self.id {
            Some(id) => self
                .gilrs
                .gamepads()
                .find(|(_, gamepad)| gamepad.id() == id)
                .map(|(_, gamepad)| gamepad)
                .or_else(|| self.gilrs.gamepads().nth(usize::from(id)).map(|(_, gamepad)| gamepad)),
            None => self.gilrs.gamepads().next().map(|(_, gamepad)| gamepad),
        }
    }

    pub fn let_go(&mut self) {
        self.previous.clear();
    }

    pub fn input(&mut self) -> GamepadInput {
        while self.gilrs.next_event().is_some() {}
        let (movement, aim, current) = {
            let Some(gamepad) = self.gamepad() else {
                self.previous.clear();
                return GamepadInput::default();
            };
            let mut movement = circular_dead_zone(gamepad.value(Axis::LeftStickX), gamepad.value(Axis::LeftStickY));
            let aim = circular_dead_zone(gamepad.value(Axis::RightStickX), gamepad.value(Axis::RightStickY));
            if button_value(&gamepad, Button::DPadLeft) > 0.0 {
                movement[0] = -1.0;
            }
            if button_value(&gamepad, Button::DPadRight) > 0.0 {
                movement[0] = 1.0;
            }
            if button_value(&gamepad, Button::DPadUp) > 0.0 {
                movement[1] = 1.0;
            }
            if button_value(&gamepad, Button::DPadDown) > 0.0 {
                movement[1] = -1.0;
            }
            let current: HashSet<Button> =
                ACTION_BUTTONS.into_iter().filter(|button| button_value(&gamepad, *button) > 0.0).collect();
            (movement, aim, current)
        };
        let pressed: HashSet<Button> = current.difference(&self.previous).copied().collect();
        let punch_held = current.contains(&Button::RightTrigger2) || current.contains(&ACTION3);
        let block_held = current.contains(&Button::LeftTrigger2);
        self.previous = current;
        GamepadInput {
            movement,
            aim,
            jump_pressed: pressed.contains(&ACTION1) || pressed.contains(&Button::LeftTrigger),
            punch_pressed: pressed.contains(&Button::RightTrigger2) || pressed.contains(&ACTION3),
            punch_held,
            throw_pressed: pressed.contains(&ACTION4),
            block_held,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{circular_dead_zone, trigger_axis, trigger_value};

    #[test]
    fn dead_zones_match_the_game() {
        assert_eq!(circular_dead_zone(0.1, 0.0), [0.0; 2]);
        assert_eq!(circular_dead_zone(1.0, 0.0), [1.0, 0.0]);
        let [x, y] = circular_dead_zone(0.55, 0.0);
        assert!((x - 0.5).abs() < 1e-6 && y == 0.0);
        assert_eq!(trigger_value(0.1), 0.0);
        assert!((trigger_value(0.55) - 0.5).abs() < 1e-6);
        assert_eq!(trigger_value(1.0), 1.0);
        assert_eq!(trigger_axis(-1.0), 0.0);
        assert_eq!(trigger_axis(1.0), 1.0);
    }

    #[test]
    fn a_full_diagonal_stick_is_normalized() {
        let [x, y] = circular_dead_zone(1.0, 1.0);
        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!((x - expected).abs() < 1e-6 && (y - expected).abs() < 1e-6);
    }
}
