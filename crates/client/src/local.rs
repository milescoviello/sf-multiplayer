use crate::event_system::MoveDirection;
use crate::keys::Bindings;
use crate::own::{GamepadChoice, OwnSettings};
use crate::pause_manager::Presses;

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
}

pub fn presses_of(button: gilrs::Button) -> Presses {
    let direction = match button {
        gilrs::Button::DPadUp => Some(MoveDirection::Up),
        gilrs::Button::DPadDown => Some(MoveDirection::Down),
        gilrs::Button::DPadLeft => Some(MoveDirection::Left),
        gilrs::Button::DPadRight => Some(MoveDirection::Right),
        _ => None,
    };
    Presses {
        command: matches!(button, gilrs::Button::Start | gilrs::Button::Select),
        action1: button == gilrs::Button::South,
        action2: button == gilrs::Button::East,
        direction,
    }
}

pub fn settings_for(device: LocalDevice) -> OwnSettings {
    match device {
        LocalDevice::Keyboard => {
            OwnSettings { bindings: Bindings::local_first(), gamepad: GamepadChoice::None, aim_from_movement: false }
        }
        LocalDevice::KeyboardSecond => {
            OwnSettings { bindings: Bindings::local_second(), gamepad: GamepadChoice::None, aim_from_movement: true }
        }
        LocalDevice::Pad(id) => {
            OwnSettings { bindings: Bindings::none(), gamepad: GamepadChoice::Device(id), aim_from_movement: false }
        }
    }
}
