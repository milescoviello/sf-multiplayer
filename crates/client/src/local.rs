use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;

use sf_server::{Config, Created, Server};
use sf_world::GameFiles;

use crate::event_system::MoveDirection;
use crate::keys::Bindings;
use crate::own::{GamepadChoice, OwnSettings};
use crate::pause_manager::Presses;

pub const LOBBY: &str = "LOCAL";
pub const MAX_PLAYERS: usize = 4;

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

pub struct Local {
    server: Arc<Server>,
    thread: Option<JoinHandle<Result<(), String>>>,
    address: SocketAddr,
}

impl Local {
    pub fn start(game_data: &Path) -> Result<(Self, SocketAddr), Box<dyn Error>> {
        Self::with_files(game_data, GameFiles::read(game_data)?)
    }

    pub fn with_files(game_data: &Path, files: GameFiles) -> Result<(Self, SocketAddr), Box<dyn Error>> {
        let config = Config {
            listen: "127.0.0.1:0".parse()?,
            maps: game_data.to_path_buf(),
            default_lobby: Some(LOBBY.to_owned()),
            http: None,
            control_token_file: None,
            created: Created::default(),
            lobbies: vec![sf_lobby::Settings {
                code: LOBBY.to_owned(),
                players: MAX_PLAYERS as u8,
                record: true,
                is_local: true,
                replay_directory: std::env::temp_dir().join("sf-client-replays"),
                ..Default::default()
            }],
        };
        let server = Server::start(&config, files).map_err(|error| -> Box<dyn Error> { error.into() })?;
        let address = server.address()?;
        let listening = server.clone();
        let thread = std::thread::spawn(move || listening.run());
        Ok((Self { server, thread: Some(thread), address }, address))
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        self.server.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LocalDevice, MAX_PLAYERS, settings_for};
    use crate::own::GamepadChoice;

    #[test]
    fn each_device_gets_its_own_controls() {
        let keyboard = settings_for(LocalDevice::Keyboard);
        assert_eq!(keyboard.gamepad, GamepadChoice::None);
        assert!(!keyboard.aim_from_movement);
        assert_eq!(keyboard.bindings.left.len(), 1);
        let second = settings_for(LocalDevice::KeyboardSecond);
        assert!(second.aim_from_movement);
        assert_eq!(second.bindings.left.len(), 1);
        assert_eq!(MAX_PLAYERS, 4);
    }
}
