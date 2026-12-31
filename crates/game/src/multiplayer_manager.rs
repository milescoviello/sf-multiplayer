use std::collections::BTreeMap;

use sf_characters::MAP;
use sf_maps::{Part, Tree};
use sf_physics::math::Vec3;

use crate::connected_client_data::ConnectedClientData;
use crate::game::Game;
use crate::matchmaking_handler::MatchmakingHandler;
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

    pub(crate) fn note_what_the_map_shares(&mut self) {
        let Some(map) = self.brawl.levels.get(&MAP).filter(|_| self.is_network_match()) else { return };
        let is_ground_weapon =
            |part: &Part| matches!(part, Part::WeaponPickup { fly_up_after, .. } if *fly_up_after >= f32::MAX);
        let nodes = map.tree.nodes.iter().enumerate();
        let lying = nodes.filter(|(_, node)| node.parts.iter().any(is_ground_weapon)).map(|(node, _)| {
            let Vec3 { y, z, .. } = map.place_of(node).position;
            (node, [y, z])
        });
        self.multiplayer_manager.temp_pre_spawned_weapons = lying.collect();
    }
}
