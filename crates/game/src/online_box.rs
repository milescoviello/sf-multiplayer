use sf_characters::START;
use sf_maps::BoxOfTheRoom;
use sf_physics::math::Vec3;
use sf_physics::script::clamp;

use crate::controller_handler::MAX_PLAYERS;
use crate::elsewhere::OnScreen;
use crate::game::Game;
use crate::matchmaking_handler::{create_steam_lobby, join_random_server};
use crate::multiplayer_manager::elsewhere::{ConnectionErrorType, Elsewhere};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Joining {
    pub joined: bool,
    pub disconnect_timer: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acts {
    Opens,
    Closes,
    TimesOut,
    Waits,
}

#[derive(Clone, Debug)]
pub struct OnlineBox {
    pub all_players_are_in: bool,
    pub counter: f32,
    pub done: bool,
    own: BoxOfTheRoom,
}

impl Joining {
    pub fn joined(&mut self) {
        self.joined = true;
    }

    fn tick_disconnect_timer(&mut self, seconds: f32) -> bool {
        const TIMEOUT_TIME: f32 = 120.0;
        self.disconnect_timer += seconds;
        self.disconnect_timer > TIMEOUT_TIME
    }
}

impl OnlineBox {
    pub fn new(own: BoxOfTheRoom) -> Self {
        Self { all_players_are_in: false, counter: 0.0, done: false, own }
    }

    pub fn update(&mut self, place: Vec3, torsos: &[Vec3], joining: &mut Joining, seconds: f32) -> Acts {
        const CLOSES_AFTER: f32 = 0.5;
        if self.done {
            let times_out = !joining.joined && joining.tick_disconnect_timer(seconds);
            return if times_out { Acts::TimesOut } else { Acts::Waits };
        }
        self.check_players(place, torsos);
        let runs = self.all_players_are_in && !torsos.is_empty();
        self.counter = clamp(if runs { self.counter + seconds } else { self.counter - seconds }, 0.0, 1.0);
        self.done = self.counter > CLOSES_AFTER;
        if self.done { Acts::Closes } else { Acts::Opens }
    }

    fn check_players(&mut self, place: Vec3, torsos: &[Vec3]) {
        const FARTHEST_ALONG: f32 = 1.0;
        const FARTHEST_UP: f32 = 0.9;
        self.all_players_are_in = torsos
            .iter()
            .all(|torso| (torso.z - place.z).abs() <= FARTHEST_ALONG && (torso.y - place.y).abs() <= FARTHEST_UP);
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
            if let Some(place) = self.brawl.place_of_the_level(START, node).filter(|_| is_there) {
                self.update_a_box(index, place, seconds);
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

    fn update_a_box(&mut self, index: usize, place: Vec3, seconds: f32) {
        let torsos: Vec<Vec3> = self.manager.players_alive.iter().map(|player| self.torso(*player)).collect();
        let own = &mut self.online_boxes[index];
        let BoxOfTheRoom { node, blockers, hosts, .. } = own.own;
        let acts = own.update(place, &torsos, &mut self.joining, seconds);
        let closes = match acts {
            Acts::Opens => false,
            Acts::Closes => true,
            Acts::TimesOut => return self.load_then_fail(ConnectionErrorType::TimeOut, String::new()),
            Acts::Waits => return,
        };
        if let Some(scene) = self.brawl.levels.get_mut(&START) {
            scene.set_flag(node as usize, !closes);
            scene.switch(&mut self.stage, blockers as usize, closes);
        }
        if closes {
            self.box_that_closes = Some(index);
            if hosts {
                create_steam_lobby(self, MAX_PLAYERS, true);
            } else {
                join_random_server(self);
            }
        }
    }
}
