use sf_characters::Input;
use sf_physics::math::{Vec3, vec3};

use crate::character_stats::CharacterStats;
use crate::game::Game;
use crate::network_player::NetworkPlayer;

pub const MAX_PLAYERS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Gamepad(usize),
    Elsewhere(usize),
}

#[derive(Clone, Debug)]
pub struct Controller {
    pub fighter: usize,
    pub player_id: usize,
    pub device: Device,
    pub input: Input,
    pub stats: CharacterStats,
    pub network: Option<NetworkPlayer>,
}

#[derive(Clone, Debug, Default)]
pub struct ControllerHandler {
    pub players: Vec<Controller>,
}

impl ControllerHandler {
    pub fn player(&self, fighter: usize) -> Option<&Controller> {
        self.players.iter().find(|player| player.fighter == fighter)
    }

    pub(crate) fn player_mut(&mut self, fighter: usize) -> Option<&mut Controller> {
        self.players.iter_mut().find(|player| player.fighter == fighter)
    }

    pub fn player_with_id(&self, player_id: usize) -> Option<&Controller> {
        self.players.iter().find(|player| player.player_id == player_id)
    }

    pub fn network_player_mut(&mut self, player_id: usize) -> Option<&mut NetworkPlayer> {
        self.players.iter_mut().find(|player| player.player_id == player_id)?.network.as_mut()
    }

    pub(crate) fn seat(&mut self, fighter: usize, player_id: usize, device: Device, network: Option<NetworkPlayer>) {
        let (input, stats) = (Input::default(), CharacterStats::default());
        let place = if network.is_some() {
            self.players.partition_point(|player| player.player_id < player_id)
        } else {
            self.players.len()
        };
        self.players.insert(place, Controller { fighter, player_id, device, input, stats, network });
    }

    pub fn player_using_device(&self, device: Device) -> Option<&Controller> {
        self.players.iter().find(|player| player.device == device)
    }

    /// The game asks the players in the order they came, so after someone left two of them can get the same color.
    fn free_player_id(&self) -> usize {
        self.players.iter().fold(0, |id, player| if player.player_id == id { id + 1 } else { id })
    }
}

impl Game {
    pub(crate) fn let_players_join(&mut self, pressed: &[Device]) {
        if self.is_network_match() {
            return;
        }
        for device in pressed {
            if self.controller_handler.player_using_device(*device).is_none() {
                self.create_player(*device);
            }
        }
    }

    fn create_player(&mut self, device: Device) -> Option<usize> {
        const BORN_AT: Vec3 = vec3(0.0, 8.0, 0.0);
        if self.controller_handler.players.len() >= MAX_PLAYERS {
            return None;
        }
        let fighter = self.brawl.join(&mut self.stage, BORN_AT)?;
        let player_id = self.controller_handler.free_player_id();
        self.controller_handler.seat(fighter, player_id, device, None);
        self.revive_player(fighter, true);
        Some(fighter)
    }

    pub fn detach_device(&mut self, device: Device) {
        if let Some(fighter) = self.controller_handler.player_using_device(device).map(|player| player.fighter) {
            self.remove_player(fighter);
        }
    }

    pub(crate) fn remove_player(&mut self, fighter: usize) {
        self.manager.players_alive.retain(|alive| *alive != fighter);
        self.controller_handler.players.retain(|player| player.fighter != fighter);
        self.manager.forget_player(fighter);
        if self.crown.crown_barrer == Some(fighter) {
            self.crown.crown_barrer = None;
        }
        self.brawl.leave(&mut self.stage, fighter);
    }
}

#[cfg(test)]
mod tests {
    use sf_characters::Input;

    use super::{CharacterStats, Controller, ControllerHandler, Device};

    fn handler(ids: &[usize]) -> ControllerHandler {
        let player = |(fighter, id): (usize, &usize)| Controller {
            fighter,
            player_id: *id,
            device: Device::Gamepad(fighter),
            input: Input::default(),
            stats: CharacterStats::default(),
            network: None,
        };
        ControllerHandler { players: ids.iter().enumerate().map(player).collect() }
    }

    #[test]
    fn a_new_player_gets_the_first_color_the_game_finds_free() {
        let id = |ids: &[usize]| handler(ids).free_player_id();
        assert_eq!((id(&[]), id(&[0, 1]), id(&[1]), id(&[0, 2])), (0, 2, 0, 1));
        assert_eq!(id(&[1, 0]), 1, "the first is asked for color 0 and the second for it as well");
    }
}
