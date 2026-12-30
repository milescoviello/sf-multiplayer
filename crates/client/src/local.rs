use crate::event_system::MoveDirection;
use crate::gamepad::circular_dead_zone;
use crate::keys::Bindings;
use crate::own::{GamepadChoice, OwnSettings};
use crate::select_me::Pad;

pub const KEYBOARD_JOIN_KEYS: &[winit::keyboard::KeyCode] = &[
    winit::keyboard::KeyCode::KeyW,
    winit::keyboard::KeyCode::KeyA,
    winit::keyboard::KeyCode::KeyS,
    winit::keyboard::KeyCode::KeyD,
    winit::keyboard::KeyCode::KeyC,
    winit::keyboard::KeyCode::KeyV,
    winit::keyboard::KeyCode::KeyB,
    winit::keyboard::KeyCode::KeyF,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalDevice {
    Keyboard,
    KeyboardSecond,
    Pad(gilrs::GamepadId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinEvent {
    Pressed(gilrs::GamepadId, gilrs::Button),
    Disconnected(gilrs::GamepadId),
}

pub struct Joins {
    gilrs: gilrs::Gilrs,
}

impl Joins {
    pub fn new() -> Result<Self, Box<gilrs::Error>> {
        let gilrs = gilrs::GilrsBuilder::new()
            .add_included_mappings(false)
            .add_env_mappings(false)
            .build()
            .map_err(Box::new)?;
        Ok(Self { gilrs })
    }

    pub fn events(&mut self) -> Vec<JoinEvent> {
        let mut events = Vec::new();
        while let Some(event) = self.gilrs.next_event() {
            match event.event {
                gilrs::ev::EventType::ButtonPressed(button, _) => events.push(JoinEvent::Pressed(event.id, button)),
                gilrs::ev::EventType::Disconnected => events.push(JoinEvent::Disconnected(event.id)),
                _ => {}
            }
        }
        events
    }

    pub fn connected(&self) -> usize {
        self.gilrs.gamepads().count()
    }

    pub fn pads(&self, pressed: &[(gilrs::GamepadId, gilrs::Button)]) -> Vec<Pad> {
        const COMMANDS: [gilrs::Button; 3] = [gilrs::Button::Start, gilrs::Button::Select, gilrs::Button::Mode];
        let pads = self.gilrs.gamepads().map(|(id, pad)| {
            let was_pressed =
                |buttons: &[gilrs::Button]| pressed.iter().any(|(own, button)| *own == id && buttons.contains(button));
            let stick = |x, y| circular_dead_zone(pad.value(x), pad.value(y)).into();
            Pad {
                command_was_pressed: was_pressed(&COMMANDS),
                action2_was_pressed: was_pressed(&[gilrs::Button::East]),
                any_button: pad.state().buttons().any(|(_, button)| button.is_pressed()),
                left_stick: stick(gilrs::Axis::LeftStickX, gilrs::Axis::LeftStickY),
                right_stick: stick(gilrs::Axis::RightStickX, gilrs::Axis::RightStickY),
            }
        });
        pads.collect()
    }
}

pub fn direction_of(button: gilrs::Button) -> Option<MoveDirection> {
    match button {
        gilrs::Button::DPadUp => Some(MoveDirection::Up),
        gilrs::Button::DPadDown => Some(MoveDirection::Down),
        gilrs::Button::DPadLeft => Some(MoveDirection::Left),
        gilrs::Button::DPadRight => Some(MoveDirection::Right),
        _ => None,
    }
}

pub fn settings_for(device: LocalDevice) -> OwnSettings {
    match device {
        LocalDevice::Keyboard => {
            OwnSettings { bindings: Bindings::local_first(), gamepad: GamepadChoice::None, has_mouse: true }
        }
        LocalDevice::KeyboardSecond => {
            OwnSettings { bindings: Bindings::local_second(), gamepad: GamepadChoice::None, has_mouse: false }
        }
        LocalDevice::Pad(id) => {
            OwnSettings { bindings: Bindings::none(), gamepad: GamepadChoice::Device(id), has_mouse: false }
        }
    }
}
