use sf_characters::START;
use sf_maps::{Part, StartScene};
use sf_physics::math::Vec3;
use sf_physics::script::turn_vector;

use crate::game::Game;
use crate::matchmaking_handler::change_lobby_type;
use crate::steam::LobbyType;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Copy, Debug)]
pub struct HostLeverHandler {
    pub is_on: bool,
    pub lever_is_active: bool,
    has_started: bool,
    is_enabled: bool,
}

impl HostLeverHandler {
    pub fn new(is_on: bool) -> Self {
        Self { is_on, lever_is_active: true, has_started: false, is_enabled: true }
    }

    pub fn start(&mut self) {
        self.lever_is_active = false;
    }

    pub fn update(&mut self, lever_forward: Option<Vec3>, is_server: bool) -> Option<LobbyType> {
        let Some(forward) = lever_forward else {
            self.is_enabled = false;
            return None;
        };
        let is_turned = forward.z < 0.0;
        if self.is_on == is_turned {
            return None;
        }
        let lobby_type = if is_turned { self.enable_lever() } else { self.disable_lever() };
        is_server.then_some(lobby_type)
    }

    pub fn set_lever_active(&mut self) {
        self.lever_is_active = true;
    }

    fn enable_lever(&mut self) -> LobbyType {
        self.is_on = true;
        LobbyType::Public
    }

    fn disable_lever(&mut self) -> LobbyType {
        self.is_on = false;
        LobbyType::FriendsOnly
    }
}

pub(crate) struct HostLever {
    node: usize,
    lever: usize,
    pub is_on: bool,
}

pub(crate) fn host_lever_in(start: &StartScene) -> Option<HostLever> {
    start.tree.nodes.iter().enumerate().find_map(|(node, own)| {
        own.parts.iter().find_map(|part| match part {
            Part::HostLever { lever, is_on } => Some(HostLever { node, lever: *lever as usize, is_on: *is_on }),
            _ => None,
        })
    })
}

impl Game {
    fn active_host_lever(&self) -> Option<usize> {
        let HostLever { node, lever, .. } = host_lever_in(self.start_scene()?)?;
        self.brawl.levels.get(&START)?.is_active(node).then_some(lever)
    }

    fn switch_the_host_lever(&mut self, lever: usize) {
        if let Some(scene) = self.brawl.levels.get_mut(&START) {
            scene.switch(&mut self.stage, lever, self.host_lever_handler.lever_is_active);
        }
    }

    pub(crate) fn update_the_host_lever(&mut self) {
        let found = self.active_host_lever().filter(|_| self.host_lever_handler.is_enabled);
        let Some(lever) = found else { return };
        if !std::mem::replace(&mut self.host_lever_handler.has_started, true) {
            self.host_lever_handler.start();
            self.switch_the_host_lever(lever);
        }
        let Some(scene) = self.brawl.levels.get(&START) else { return };
        let is_there = scene.body_with(lever).is_some();
        let forward = is_there.then(|| turn_vector(scene.place_of(lever).rotation, FORWARD));
        let is_server = self.multiplayer_manager.is_server();
        if let Some(lobby_type) = self.host_lever_handler.update(forward, is_server) {
            change_lobby_type(self, lobby_type);
        }
    }

    pub(crate) fn set_the_host_lever_active(&mut self) {
        if let Some(lever) = self.active_host_lever() {
            self.host_lever_handler.set_lever_active();
            self.switch_the_host_lever(lever);
        }
    }
}
