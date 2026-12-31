use sf_incontrol::GamePadState;

use crate::gamepad::raw_state_of;
use crate::hands::{GamepadChoice, HandsSettings};
use crate::keys::Bindings;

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
    Bot(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinEvent {
    Pressed(gilrs::GamepadId),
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
                gilrs::ev::EventType::ButtonPressed(..) => events.push(JoinEvent::Pressed(event.id)),
                gilrs::ev::EventType::Disconnected => events.push(JoinEvent::Disconnected(event.id)),
                _ => {}
            }
        }
        events
    }

    pub fn connected(&self) -> usize {
        self.gilrs.gamepads().count()
    }

    pub fn pads(&self) -> Vec<GamePadState> {
        self.gilrs.gamepads().map(|(_, pad)| GamePadState::new(Some(raw_state_of(&pad)))).collect()
    }
}

pub fn settings_for(device: LocalDevice) -> HandsSettings {
    match device {
        LocalDevice::Keyboard => {
            HandsSettings { bindings: Bindings::local_first(), gamepad: GamepadChoice::None, has_mouse: true }
        }
        LocalDevice::KeyboardSecond => {
            HandsSettings { bindings: Bindings::local_second(), gamepad: GamepadChoice::None, has_mouse: false }
        }
        LocalDevice::Bot(_) => {
            HandsSettings { bindings: Bindings::none(), gamepad: GamepadChoice::None, has_mouse: false }
        }
        LocalDevice::Pad(id) => {
            HandsSettings { bindings: Bindings::none(), gamepad: GamepadChoice::Device(id), has_mouse: false }
        }
    }
}
