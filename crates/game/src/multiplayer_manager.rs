use std::collections::BTreeMap;

use sf_characters::MAP;
use sf_maps::{Part, Tree};
use sf_physics::math::{Vec3, vec3};
use sf_stage::{Guided, Level};

use crate::connected_client_data::ConnectedClientData;
use crate::controller_handler::Device;
use crate::game::Game;
use crate::map_wrapper::MapWrapper;
use crate::matchmaking_handler::MatchmakingHandler;
use crate::network_player::NetworkPlayer;
use crate::p2p_package_handler::P2PPackageHandler;
use crate::steam::Steam;
use crate::update_index_handler::UpdateIndexHandler;

pub mod arriving;
pub mod clients;
pub mod elsewhere;
pub mod joining;
pub mod leaving;
mod numbers;
mod passing_on;
mod spawning;

pub use clients::{KickResponse, MAX_SECONDS_UNTIL_AUTO_START};
pub use numbers::{Dictionary, Shared};
pub use spawning::NetworkSpawnable;

#[derive(Clone, Debug, Default)]
pub struct MultiplayerManager {
    pub steam: Steam,
    pub matchmaking_handler: MatchmakingHandler,
    pub packet_handler: P2PPackageHandler,
    pub connected_clients: Vec<Option<ConnectedClientData>>,
    pub local_player_index: u8,
    pub local_chat_manager: Option<usize>,
    pub syncable_objects_have_control: bool,
    pub update_index_handler: UpdateIndexHandler,
    pub last_time_stamp: u32,
    pub players: Vec<Option<usize>>,
    pub has_been_initialized_from_server: bool,
    pub has_been_accepted_from_server: bool,
    time: f32,
    delta_time: f32,
    routines: Vec<joining::Routine>,
    pub spawned_weapons: Dictionary<u16, Shared>,
    pub spawned_syncable_objects: Dictionary<u16, Shared>,
    pub destructible_pieces: Dictionary<[u32; 2], usize>,
    pub destructible_pieces_runtime: Dictionary<u16, usize>,
    pub network_spawnable_objects: Vec<NetworkSpawnable>,
    pub temp_pre_spawned_weapons: Vec<(usize, [f32; 2])>,
    pub places: BTreeMap<usize, usize>,
    synced_objects: Vec<Guided>,
    map_data_objects: Vec<(usize, [f32; 2])>,
}

const MOST_PLAYERS: usize = 4;

impl MultiplayerManager {
    pub fn new() -> Self {
        Self { connected_clients: vec![None; MOST_PLAYERS], players: vec![None; MOST_PLAYERS], ..Self::default() }
    }

    pub(crate) fn with_spawnables(spawnables: &[Tree]) -> Self {
        let is_a_weapon = |own: &Tree| {
            let mut parts = own.nodes.iter().take(1).flat_map(|node| &node.parts);
            parts.any(|part| matches!(part, Part::WeaponPickup { .. }))
        };
        let object = |own: &Tree| NetworkSpawnable { name: own.name.clone(), is_a_weapon: is_a_weapon(own) };
        Self { network_spawnable_objects: spawnables.iter().map(object).collect(), ..Self::new() }
    }

    pub fn awake(&mut self) {
        self.matchmaking_handler.is_network_match = false;
        self.last_time_stamp = 0;
    }
}

impl Game {
    pub fn is_network_match(&self) -> bool {
        self.multiplayer_manager.matchmaking_handler.is_network_match
    }

    pub fn on_scene_started(&mut self) {
        self.multiplayer_manager.matchmaking_handler.is_network_match = true;
        self.stage.side = self.side();
        self.online_room.go_back();
    }

    pub fn on_player_spawned(&mut self, player_id: usize, place: Vec3, is_controlled_here: bool) -> Option<usize> {
        self.remove_client(player_id);
        let fighter = self.brawl.join(&mut self.stage, place)?;
        self.brawl.fighters[fighter].controller.has_control = is_controlled_here;
        if !is_controlled_here {
            self.brawl.fighters[fighter].hold(&self.brawl.anatomy, &mut self.stage, true);
        }
        let device = if is_controlled_here { Device::Keyboard } else { Device::Elsewhere(player_id) };
        self.controller_handler.seat(fighter, player_id, device, true);
        self.network_players.insert(fighter, NetworkPlayer::default());
        Some(fighter)
    }

    pub fn spawn_player(&mut self, player_id: usize, is_controlled_here: bool, waits: bool) {
        const WAITS_AT: Vec3 = vec3(0.0, -100.0, 0.0);
        const JOINS_A_FIGHT_AT: Vec3 = vec3(0.0, 12.0, 0.0);
        let place = match (waits, self.is_in_lobby()) {
            (true, _) => WAITS_AT,
            (false, true) => Vec3::ZERO,
            (false, false) => JOINS_A_FIGHT_AT,
        };
        let Some(fighter) = self.on_player_spawned(player_id, place, is_controlled_here) else { return };
        if waits {
            self.brawl.forced_die(&mut self.stage, fighter, self.realtime);
        } else {
            self.revive_player(fighter, true);
        }
    }

    pub fn spawn_player_dummy(&mut self, player_id: usize) {
        const WAITS_FOR_ITS_FIRST_PACKAGE_AT: Vec3 = vec3(0.0, -10.0, 0.0);
        if let Some(fighter) = self.on_player_spawned(player_id, WAITS_FOR_ITS_FIRST_PACKAGE_AT, false) {
            self.revive_player(fighter, true);
        }
    }

    pub fn remove_client(&mut self, player_id: usize) {
        if let Some(fighter) = self.controller_handler.player_with_id(player_id).map(|player| player.fighter) {
            self.remove_player(fighter);
        }
    }

    pub fn on_map_changed(&mut self, next: MapWrapper, winner: Option<usize>) {
        self.multiplayer_manager.synced_objects.clear();
        self.stop_the_travel_underway();
        self.network_all_players_died_but_one(next, winner);
    }

    pub(crate) fn note_what_the_map_shares(&mut self) {
        let Some(map) = self.brawl.levels.get(&MAP).filter(|_| self.is_network_match()) else { return };
        let beside_the_screen = if self.is_inside_lobby() { Vec3::ZERO } else { map.place_of(0).position };
        let is_ground_weapon =
            |part: &Part| matches!(part, Part::WeaponPickup { fly_up_after, .. } if *fly_up_after >= f32::MAX);
        let nodes = map.tree.nodes.iter().enumerate();
        let lying = nodes.filter(|(_, node)| node.parts.iter().any(is_ground_weapon)).map(|(node, _)| {
            let Vec3 { y, z, .. } = map.place_of(node).position - beside_the_screen;
            (node, [y, z])
        });
        self.multiplayer_manager.temp_pre_spawned_weapons = lying.collect();
        self.multiplayer_manager.map_data_objects =
            if self.is_inside_lobby() { vec![] } else { map.keys_of_the_platforms() };
    }

    pub(crate) fn init_synced_objects(&mut self) {
        let map = self.brawl.levels.get_mut(&MAP);
        let held = map.map(|map| map.hold_what_the_host_moves(&mut self.stage));
        self.multiplayer_manager.synced_objects = held.unwrap_or_default();
    }

    pub(crate) fn move_the_synced_objects(&mut self, seconds: f32) {
        let Some(map) = self.brawl.levels.get_mut(&MAP) else { return };
        self.multiplayer_manager.synced_objects.iter().for_each(|own| own.go_on(map, &mut self.stage, seconds));
    }

    pub fn on_object_moved(&mut self, index: u16, position: [f32; 2], up: [f32; 2]) {
        let Some(map) = self.brawl.levels.get(&MAP) else { return };
        for own in self.multiplayer_manager.synced_objects.iter_mut().filter(|own| own.index == index) {
            own.hear(map, position, up, self.clock.time);
        }
    }

    pub fn on_map_data_recieved(&mut self, key: [f32; 2], state: &[u8]) {
        let Some(map) = self.brawl.levels.get_mut(&MAP) else { return };
        let is_meant = |own: &[f32; 2]| own.map(f32::to_bits) == key.map(f32::to_bits);
        for (node, _) in self.multiplayer_manager.map_data_objects.iter().filter(|(_, own)| is_meant(own)) {
            map.follow_the_host(&mut self.stage, *node, state);
        }
    }

    pub fn on_map_info_recieved(&mut self, info: &[u8]) {
        if let Some(map) = self.brawl.levels.get_mut(&MAP) {
            Level::hear_a_map_info(map, &mut self.stage, info);
        }
    }
}
