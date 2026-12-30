use sf_characters::CharacterStats;
use sf_physics::math::Vec3;
use sf_protocol::SteamId;

use super::MultiplayerManager;
use super::numbers::Shared;
use crate::map_wrapper::MapWrapper;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionErrorType {
    TimeOut,
    MatchFull,
    NoConnection,
    NoConnectionToHost,
    Unknown,
    SteamNotInit,
    InvalidVersion,
    Kicked,
    DownloadFailure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterTheDownload {
    Nothing,
    SpawnPlayer { starts_the_match: bool },
    LoadMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponToMake {
    OfTheSelection(u8),
    WithNumber(i32),
    WithOverflow(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponFacts {
    pub id: i32,
    pub movement_ability: Option<i32>,
    pub is_unending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Syncing {
    pub index: u16,
    pub sync_rotation: bool,
    pub dont_sync_for_seconds: f32,
    pub glides_like_a_weapon: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leap {
    pub velocity: Vec3,
    pub spin: Vec3,
    pub fastest_spin: f32,
}

/// A call can lead back into the manager, so its functions reach it through the game and never borrow it across one.
pub trait Elsewhere {
    fn manager(&mut self) -> &mut MultiplayerManager;

    fn kill_player(&mut self, player: usize);
    fn kill_all_players(&mut self) -> usize;
    fn disable_all_players(&mut self);
    fn save_devices_for_next_game(&mut self, players: &[Option<usize>]);
    fn saved_devices(&self) -> usize;
    fn players_alive(&self) -> usize;
    fn is_in_fight(&self) -> bool;
    fn is_in_lobby(&self) -> bool;
    fn last_map_number(&self) -> MapWrapper;
    fn set_last_map_number(&mut self, map: MapWrapper);
    fn begin_to_load_a_map(&mut self);
    fn network_all_players_died_but_one(&mut self, map: MapWrapper, winner: u8);
    fn start_count_down(&mut self);
    fn start_match_without_a_flight(&mut self, map: MapWrapper);

    fn instantiate_player(&mut self, position: Vec3, euler_angles: Vec3) -> usize;
    fn color_player(&mut self, player: usize, seat: usize);
    fn seat_player(&mut self, player: usize, seat: usize);
    fn set_active(&mut self, player: usize);
    fn take_local_control(&mut self, player: usize);
    fn revive_player(&mut self, player: usize);
    fn forced_die(&mut self, player: usize);
    fn do_block(&mut self, player: usize);
    fn pick_up_weapon(&mut self, player: usize, weapon_id: i32);
    fn set_movement_ability(&mut self, player: usize, ability: i32);
    fn destroy_player(&mut self, player: usize);
    fn stats_of(&self, player: usize) -> CharacterStats;
    fn set_stats_of(&mut self, player: usize, stats: CharacterStats);

    fn instantiate_weapon(&mut self, weapon: WeaponToMake, position: Vec3, toward: Option<Vec3>) -> Shared;
    fn instantiate_network_object(&mut self, index: u16, position: Vec3, euler_angles: Vec3) -> Shared;
    fn init_network(&mut self, weapon: Shared, weapon_spawn_id: u16);
    fn init_network_index(&mut self, object: Shared, syncing: Syncing);
    fn stop_syncing(&mut self, weapon: Shared);
    fn leap(&mut self, weapon: Shared, leap: Leap);
    fn change_to_present(&mut self, weapon: Shared);
    fn weapon_facts(&self, weapon: Shared) -> WeaponFacts;
    fn destroy(&mut self, object: Shared);
    fn synced_objects_without_weapons(&self) -> Vec<Shared>;
    fn init_synced_object(&mut self, object: Shared);
    fn set_map_data(&mut self, node: usize, state: &[u8]);
    fn recieve_map_info(&mut self, info: &[u8]);
    fn find_weapon_id(&self, weapon: Shared) -> Option<u8>;
    fn sync_index_of(&self, weapon: Shared) -> u16;
    fn update_host(&mut self, synced: Shared);

    fn has_a_box(&self) -> bool;
    fn play_box_animation(&mut self);
    fn box_joined(&mut self);
    fn init_the_ui(&mut self);
    fn let_the_text_stay(&mut self);
    fn update_the_ui(&mut self);
    fn refresh_win_texts(&mut self);
    fn load_for_seconds(&mut self, seconds: f32);
    fn stop_loading(&mut self);
    fn load_then_fail(&mut self, error: ConnectionErrorType, extra: String);
    fn go_back(&mut self);
    fn set_lever_active(&mut self);

    fn remove_all_local_maps_from_workshop_cycle(&mut self);
    fn all_custom_maps_active(&self) -> Vec<u64>;
    fn new_map_cycle_loaded(&mut self, maps: &[u64], then: AfterTheDownload) -> bool;

    fn options_data(&self) -> [u8; 4];
    fn network_options_changed(&mut self, data: &[u8]);
    fn network_map_changed(&mut self, maps: u8);

    fn close_session(&mut self, user: SteamId);
    fn set_lobby_joinable(&mut self, is_joinable: bool);
    fn set_lobby_data(&mut self, key: &str, value: &str);
    fn disconnect(&mut self, show_screen: bool);
    fn try_reconnect(&mut self);
}
