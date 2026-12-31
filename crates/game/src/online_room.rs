use sf_characters::{Limb, START};
use sf_maps::NodeId;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::distance;

use crate::game::{Game, Happening};

const ONLINE_SIDE_BEYOND: f32 = -18.5;
const SECONDS_BETWEEN_SWITCHES: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
pub struct OnlineRoom {
    pub players_close_enough: usize,
    pub players_alive: usize,
    pub players_in_online_room: bool,
    pub has_started: bool,
    is_enabled: bool,
    door_start: Vec3,
    since_switch: f32,
}

impl OnlineRoom {
    pub fn new(door_start: Vec3) -> Self {
        Self {
            players_close_enough: 0,
            players_alive: 0,
            players_in_online_room: false,
            has_started: false,
            is_enabled: true,
            door_start,
            since_switch: 1.0,
        }
    }

    pub fn go_back(&mut self, enable: &[NodeId], disable: &[NodeId], mut set_active: impl FnMut(usize, bool)) {
        for (nodes, is_active) in [(enable, true), (disable, false)] {
            for node in nodes {
                set_active(*node as usize, is_active);
            }
        }
        self.is_enabled = false;
    }

    pub fn shows_the_local_side(&self) -> bool {
        self.has_started || !self.is_enabled || !self.players_in_online_room
    }
}

impl Game {
    pub(crate) fn go_back_from_the_online_room(&mut self) {
        let start = self.files.pack.start.as_ref();
        if let Some((start, scene)) = start.zip(self.brawl.levels.get_mut(&START)) {
            let (enable, disable) = (&start.enabled_when_online, &start.disabled_when_online);
            self.online_room.go_back(enable, disable, |node, is_active| {
                scene.switch(&mut self.stage, node, is_active);
            });
        }
    }

    pub(crate) fn update_the_online_room(&mut self, door: usize, seconds: f32) {
        if self.online_room.has_started || !self.online_room.is_enabled {
            return;
        }
        self.online_room.since_switch += seconds;
        let torsos: Vec<Vec3> = self.manager.players_alive.iter().map(|player| self.torso(*player)).collect();
        let is_online_side = |torso: &Vec3| torso.z < ONLINE_SIDE_BEYOND;
        let are_on_both_sides = torsos.iter().any(is_online_side) && !torsos.iter().all(is_online_side);
        self.check_door(door, &torsos, are_on_both_sides);
        let is_beyond = |torso: &Vec3| {
            if self.online_room.players_in_online_room {
                torso.z > ONLINE_SIDE_BEYOND
            } else {
                torso.z < ONLINE_SIDE_BEYOND
            }
        };
        if torsos.iter().any(is_beyond) && self.online_room.since_switch > SECONDS_BETWEEN_SWITCHES {
            self.switch_the_room();
        }
    }

    fn check_door(&mut self, door: usize, torsos: &[Vec3], are_on_both_sides: bool) {
        const CLOSE_ENOUGH: f32 = 3.0;
        let start = self.online_room.door_start;
        let close = torsos.iter().filter(|torso| distance(**torso, start) < CLOSE_ENOUGH).count();
        (self.online_room.players_close_enough, self.online_room.players_alive) = (close, torsos.len());
        let is_open = !torsos.is_empty() && close == torsos.len() || are_on_both_sides;
        if let Some(room) = self.brawl.levels.get_mut(&START) {
            room.set_state1(door, !is_open);
        }
    }

    fn switch_the_room(&mut self) {
        const HEIGHT: f32 = -8.0;
        const ONLINE_SIDE: f32 = -22.0;
        const LOCAL_SIDE: f32 = -15.0;
        let goes_online = !self.online_room.players_in_online_room;
        self.online_room.players_in_online_room = goes_online;
        self.online_room.since_switch = 0.0;
        let side = if goes_online { ONLINE_SIDE } else { LOCAL_SIDE };
        for player in self.manager.players_alive.clone() {
            let up = HEIGHT + self.stage.random.between(-1.0, 1.0);
            let along = side + self.stage.random.between(-1.0, 1.0);
            let by = vec3(0.0, up, along) - self.torso(player);
            self.happened.push(Happening::LeftATrail { player, moved_by: by });
            self.brawl.fighters[player].move_the_root_by(&self.brawl.anatomy, &mut self.stage, by);
        }
    }

    pub(crate) fn torso(&self, player: usize) -> Vec3 {
        let torso = self.brawl.fighters[player].bodies[Limb::Torso as usize];
        self.stage.scene.place_of_the_object(torso).position
    }
}
