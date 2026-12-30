use sf_characters::START;
use sf_maps::BoxOfTheRoom;

use crate::controller_handler::MAX_PLAYERS;
use crate::elsewhere::OnScreen;
use crate::game::{Game, Happening};
use crate::matchmaking_handler::{create_steam_lobby, join_random_server};
use crate::multiplayer_manager::elsewhere::{ConnectionErrorType, Elsewhere};

const SECONDS_UNTIL_IT_CLOSES: f32 = 0.5;

#[derive(Clone, Debug)]
pub struct OnlineBox {
    all_players_are_in: bool,
    counter: f32,
    done: bool,
    own: BoxOfTheRoom,
}

impl OnlineBox {
    pub(crate) fn new(own: BoxOfTheRoom) -> Self {
        Self { all_players_are_in: false, counter: 0.0, done: false, own }
    }
}

impl Game {
    pub fn particles_that_play_in_the_room(&self) -> impl Iterator<Item = usize> {
        self.online_boxes.iter().filter(|own| own.done).map(|own| own.own.particles_in_the_room as usize)
    }

    pub(crate) fn update_the_online_boxes(&mut self, seconds: f32) {
        for index in 0..self.online_boxes.len() {
            let node = self.online_boxes[index].own.node as usize;
            let is_there = self.brawl.levels.get(&START).is_some_and(|scene| scene.is_active(node));
            if is_there && !self.online_boxes[index].done {
                self.update_a_box(index, seconds);
            } else if is_there && !self.has_joined {
                self.tick_disconnect_timer(seconds);
            }
        }
    }

    pub(crate) fn play_the_animation_of_the_box(&mut self) {
        let Some(own) = self.box_that_closes.map(|index| self.online_boxes[index].own) else { return };
        if let Some(scene) = self.brawl.levels.get_mut(&START) {
            scene.play_animation(&mut self.stage, own.node as usize);
        }
    }

    pub(crate) fn start_loading(&mut self) {
        self.show(OnScreen::Loads);
        self.online_boxes.iter_mut().take(1).for_each(|own| own.done = true);
    }

    fn tick_disconnect_timer(&mut self, seconds: f32) {
        const TIMEOUT_TIME: f32 = 120.0;
        self.disconnect_timer += seconds;
        if self.disconnect_timer > TIMEOUT_TIME {
            self.load_then_fail(ConnectionErrorType::TimeOut, String::new());
        }
    }

    fn update_a_box(&mut self, index: usize, seconds: f32) {
        self.check_players(index);
        let is_someone_alive = !self.manager.players_alive.is_empty();
        let own = &mut self.online_boxes[index];
        let runs = own.all_players_are_in && is_someone_alive;
        own.counter = (own.counter + if runs { seconds } else { -seconds }).clamp(0.0, 1.0);
        let closes = own.counter > SECONDS_UNTIL_IT_CLOSES;
        own.done = closes;
        let BoxOfTheRoom { node, blockers, hosts, .. } = own.own;
        if let Some(scene) = self.brawl.levels.get_mut(&START) {
            scene.set_flag(node as usize, !closes);
            scene.switch(&mut self.stage, blockers as usize, closes);
        }
        if closes {
            self.box_that_closes = Some(index);
            self.happened.push(Happening::GoesOnline { hosts });
            if hosts {
                create_steam_lobby(self, MAX_PLAYERS, true);
            } else {
                join_random_server(self);
            }
        }
    }

    fn check_players(&mut self, index: usize) {
        const FARTHEST_ALONG: f32 = 1.0;
        const FARTHEST_UP: f32 = 0.9;
        let node = self.online_boxes[index].own.node as usize;
        let Some(place) = self.brawl.place_of_the_level(START, node) else { return };
        self.online_boxes[index].all_players_are_in = self.manager.players_alive.iter().all(|player| {
            let torso = self.torso(*player);
            (torso.z - place.z).abs() <= FARTHEST_ALONG && (torso.y - place.y).abs() <= FARTHEST_UP
        });
    }
}
