use sf_characters::Input;
use sf_physics::math::{Vec3, vec3};

use crate::character_stats::CharacterStats;
use crate::game::Game;

pub const MAX_PLAYERS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Gamepad(usize),
}

#[derive(Clone, Debug)]
pub struct Controller {
    pub fighter: usize,
    pub player_id: usize,
    pub device: Device,
    pub input: Input,
    pub stats: CharacterStats,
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
        self.brawl.fighters[fighter].health_options = self.options.health;
        let player_id = self.controller_handler.free_player_id();
        let (input, stats) = (Input::default(), CharacterStats::default());
        self.controller_handler.players.push(Controller { fighter, player_id, device, input, stats });
        self.revive_player(fighter);
        Some(fighter)
    }

    pub fn detach_device(&mut self, device: Device) {
        let Some(fighter) = self.controller_handler.player_using_device(device).map(|player| player.fighter) else {
            return;
        };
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
