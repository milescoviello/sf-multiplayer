use sf_characters::START;
use sf_maps::BoxOfTheRoom;

use crate::game::{Game, Happening};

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
            }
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
            self.happened.push(Happening::GoesOnline { hosts });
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
