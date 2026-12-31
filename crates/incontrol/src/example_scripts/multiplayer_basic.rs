use sf_physics::math::{Vec3, vec3};

use super::{GLASS, Gui, LINE, Look, Spin, buttons, first_color, line};
use crate::{DeviceId, InputDevice, InputManager};

pub(super) const MAX_PLAYERS: usize = 4;

pub(super) fn places() -> Vec<Vec3> {
    vec![vec3(-1.0, 1.0, -10.0), vec3(1.0, 1.0, -10.0), vec3(-1.0, -1.0, -10.0), vec3(1.0, -1.0, -10.0)]
}

pub(super) fn show_the_players(players: usize, how_to_join: &str, gui: &mut impl Gui) {
    let top = 10.0;
    gui.label(line(10.0, top, 300.0), &format!("Active players: {players}/{MAX_PLAYERS}"));
    if players < MAX_PLAYERS {
        gui.label(line(10.0, top + LINE, 300.0), how_to_join);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    pub position: Vec3,
    pub device: Option<DeviceId>,
}

impl Player {
    pub fn update(&self, manager: &InputManager, delta_time: f32) -> Look {
        let Some(id) = self.device else { return Look { spin: None, color: GLASS } };
        let device = manager.device(id);
        Look { spin: Some(Spin::after(delta_time, device)), color: Self::get_color_from_input(device) }
    }

    fn get_color_from_input(device: Option<&InputDevice>) -> crate::Color {
        first_color(buttons(device, |button| button.is_pressed()))
    }
}

#[derive(Clone, Debug)]
pub struct PlayerManager {
    player_positions: Vec<Vec3>,
    pub players: Vec<Player>,
}

impl Default for PlayerManager {
    fn default() -> Self {
        Self { player_positions: places(), players: Vec::with_capacity(MAX_PLAYERS) }
    }
}

impl PlayerManager {
    pub fn update(&mut self, manager: &InputManager) {
        let Some(device) = manager.active_device() else { return };
        if join_button_was_pressed_on_device(device) && self.there_is_no_player_using_device(device.id) {
            self.create_player(device.id);
        }
    }

    fn find_player_using_device(&self, device: DeviceId) -> Option<usize> {
        self.players.iter().position(|player| player.device == Some(device))
    }

    fn there_is_no_player_using_device(&self, device: DeviceId) -> bool {
        self.find_player_using_device(device).is_none()
    }

    pub fn on_device_detached(&mut self, device: DeviceId) {
        if let Some(player) = self.find_player_using_device(device) {
            self.remove_player(player);
        }
    }

    fn create_player(&mut self, device: DeviceId) {
        if self.players.len() < MAX_PLAYERS {
            let position = self.player_positions.remove(0);
            self.players.push(Player { position, device: Some(device) });
        }
    }

    fn remove_player(&mut self, player: usize) {
        let player = self.players.remove(player);
        self.player_positions.insert(0, player.position);
    }

    pub fn on_gui(&self, gui: &mut impl Gui) {
        show_the_players(self.players.len(), "Press a button to join!", gui);
    }
}

fn join_button_was_pressed_on_device(device: &InputDevice) -> bool {
    buttons(Some(device), |button| button.was_pressed()).contains(&true)
}
