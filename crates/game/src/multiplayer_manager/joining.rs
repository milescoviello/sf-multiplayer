use sf_characters::CharacterStats;
use sf_physics::math::Vec3;
use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, SteamId};

use super::arriving::{on_weapon_there, spawn_player_dummy};
use super::elsewhere::{AfterTheDownload, Elsewhere, WeaponToMake};
use super::leaving::maps_of_the_cycle;
use super::numbers::Shared;
use super::{MultiplayerManager, sockets};
use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::connected_client_data::ConnectedClientData;
use crate::map_wrapper::MapWrapper;
use crate::matchmaking_handler::{disconnect, set_lobby_joinable, try_reconnect};
use crate::network_player;
use crate::p2p_package_handler::Way;
use crate::steam::LobbyType;

const SECONDS_TO_BE_ACCEPTED: f32 = 5.0;
const SECONDS_TO_BE_INITIALIZED: f32 = 5.0;
const SECONDS_OF_THE_CLOSING_BOX: f32 = 3.0;
const SECONDS_UNDER_THE_LOADING_SCREEN: f32 = 0.5;
const CUSTOM_ONLINE: u8 = 2;
const NO_WEAPON: u8 = u8::MAX;
const NO_NUMBER: u16 = u16::MAX;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Routine {
    TimeOutIfNotAccepted { max_out: f32, time: f32 },
    TimeOutIfNotInitialized { max_out: f32 },
    HostInit { until: f32, box_is_closed: bool },
    InitDataFromServer { until: f32, box_is_closed: bool, data: Vec<u8> },
}

pub fn start(game: &mut impl Elsewhere) {
    game.manager().packet_handler.init();
    disconnect(game, false);
}

pub fn on_match_start(game: &mut impl Elsewhere) {
    game.start_count_down();
}

pub fn on_scene_started(game: &mut impl Elsewhere) {
    let manager = game.manager();
    manager.matchmaking_handler.is_network_match = true;
    manager.last_time_stamp = manager.steam.server_real_time;
    manager.clear_weapons();
    manager.clear_destructible_pieces();
    manager.clear_syncable_objects();
    manager.connected_clients = vec![None; manager.steam.lobby_member_limit];
    game.remove_all_local_maps_from_workshop_cycle();
    if game.manager().is_server() {
        host_init(game);
    } else {
        request_client_init(game.manager());
    }
}

pub fn request_client_init(manager: &mut MultiplayerManager) {
    manager.send_to_server(&[], MsgType::CLIENT_REQUESTING_ACCEPTING);
    let max_out = manager.time + SECONDS_TO_BE_ACCEPTED;
    wait_to_be_accepted(manager, max_out, 1.0);
}

fn wait_to_be_accepted(manager: &mut MultiplayerManager, max_out: f32, mut time: f32) {
    const SECONDS_BETWEEN_REQUESTS: f32 = 1.0;
    if time >= SECONDS_BETWEEN_REQUESTS {
        manager.send_to_server(&[], MsgType::CLIENT_REQUESTING_ACCEPTING);
        time = 0.0;
    }
    time += manager.delta_time;
    manager.routines.push(Routine::TimeOutIfNotAccepted { max_out, time });
}

pub fn on_client_accepted_by_server(game: &mut impl Elsewhere) -> Result<(), Thrown> {
    let (saved_devices, players_alive) = (game.saved_devices(), game.players_alive());
    let manager = game.manager();
    if manager.has_been_accepted_from_server {
        return Ok(());
    }
    manager.has_been_accepted_from_server = true;
    manager.request_player_index(saved_devices, players_alive)?;
    if !manager.has_been_initialized_from_server {
        let max_out = manager.time + SECONDS_TO_BE_INITIALIZED;
        manager.routines.push(Routine::TimeOutIfNotInitialized { max_out });
    }
    Ok(())
}

fn host_init(game: &mut impl Elsewhere) {
    game.init_the_ui();
    game.box_joined();
    if game.has_a_box() {
        close_the_box(game);
        let until = game.manager().time + SECONDS_OF_THE_CLOSING_BOX;
        game.manager().routines.push(Routine::HostInit { until, box_is_closed: false });
    } else {
        _ = become_the_host(game);
    }
}

fn close_the_box(game: &mut impl Elsewhere) {
    game.disable_all_players();
    game.play_box_animation();
}

fn become_the_host(game: &mut impl Elsewhere) -> Result<(), Thrown> {
    game.go_back();
    if game.manager().matchmaking_handler.lobby_type != LobbyType::Public {
        game.set_lever_active();
    }
    let players_here = game.kill_all_players();
    let own = game.manager().server_id();
    for _ in 0..players_here {
        add_client_to_list(game, own, false, true)?;
    }
    if players_here == 1 {
        game.manager().spawn_player();
    } else {
        game.manager().spawn_all_players_on_this_machine();
    }
    game.let_the_text_stay();
    set_lobby_joinable(game);
    Ok(())
}

pub fn on_init_from_server(game: &mut impl Elsewhere, data: &[u8]) {
    const ACCEPTED: u8 = 1;
    game.init_the_ui();
    let Some(answer) = data.first() else { return };
    if *answer != ACCEPTED {
        try_reconnect(game);
        return;
    }
    game.box_joined();
    game.manager().packet_handler.pause_traffic = true;
    if game.has_a_box() {
        close_the_box(game);
        let until = game.manager().time + SECONDS_OF_THE_CLOSING_BOX;
        let data = data.to_vec();
        game.manager().routines.push(Routine::InitDataFromServer { until, box_is_closed: false, data });
    } else {
        _ = init_data_from_server_recieved(game, data);
    }
}

fn stats(data: &mut BinaryReader) -> Result<CharacterStats, Thrown> {
    Ok(CharacterStats {
        wins: data.u32()?,
        kills: data.u32()?,
        deaths: data.u32()?,
        suicides: data.u32()?,
        falls: data.u32()?,
        crown_steals: data.u32()?,
        bullets_hit: data.u32()?,
        bullets_missed: data.u32()?,
        bullets_shot: data.u32()?,
        blocks: data.u32()?,
        punches_landed: data.u32()?,
        weapons_picked_up: data.u32()?,
        weapons_thrown: data.u32()?,
    })
}

fn is_the_lobby_after(game: &mut impl Elsewhere, data: &mut BinaryReader) -> Result<bool, Thrown> {
    if game.manager().is_on_sockets {
        return Ok(data.i32()? == 0);
    }
    let (map_type, length) = (data.u8()?, data.i32()?);
    let length = usize::try_from(length).map_err(|_| Thrown::ArgumentOutOfRange)?;
    game.set_last_map_number(MapWrapper { map_type, map_data: data.up_to(length).to_vec() });
    Ok(game.is_in_lobby())
}

fn take_a_seat(
    game: &mut impl Elsewhere,
    data: &mut BinaryReader,
    seat: usize,
    is_private: bool,
) -> Result<(), Thrown> {
    let client = SteamId(data.u64()?);
    let manager = game.manager();
    if !manager.is_on_sockets && client == SteamId::UNASSIGNED {
        return Ok(());
    }
    let is_here = client == manager.steam.own;
    manager.connected_clients[seat] = Some(if manager.is_on_sockets {
        ConnectedClientData::over_a_socket(SteamId::UNASSIGNED, client.0.to_string())
    } else {
        ConnectedClientData::new(client)
    });
    if !is_here {
        let player = spawn_player_dummy(game, seat)?;
        let stats = stats(data)?;
        if is_private {
            game.set_stats_of(player, stats);
        }
    }
    Ok(())
}

fn put_a_weapon_there(game: &mut impl Elsewhere, data: &mut BinaryReader) -> Result<(), Thrown> {
    let weapon_spawn_id = data.u16()?;
    if weapon_spawn_id == NO_NUMBER {
        return Ok(());
    }
    let (sync_index, weapon_id) = (data.u16()?, data.u8()?);
    if weapon_id != NO_WEAPON {
        let weapon = game.instantiate_weapon(WeaponToMake::WithOverflow(weapon_id), Vec3::ZERO, None);
        on_weapon_there(game, weapon.ok_or(Thrown::NullReference)?, weapon_spawn_id, sync_index, true);
    }
    Ok(())
}

fn custom_maps(game: &mut impl Elsewhere, data: &mut BinaryReader) -> Result<Vec<u64>, Thrown> {
    if game.manager().is_on_sockets {
        return data.maps();
    }
    let map = game.last_map_number();
    if map.map_type != CUSTOM_ONLINE {
        return Ok(Vec::new());
    }
    let number = map.map_data.first_chunk().ok_or(Thrown::WrongArgument)?;
    Ok(vec![u64::from_le_bytes(*number)])
}

fn init_data_from_server_recieved(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    const BYTES_OF_THE_OPTIONS: usize = 4;
    game.kill_all_players();
    let is_private = game.manager().matchmaking_handler.lobby_type != LobbyType::Public;
    let mut data = BinaryReader::new(data);
    data.u8()?;
    let player_index = data.u8()?;
    let is_in_lobby = is_the_lobby_after(game, &mut data)?;
    for seat in 0..game.manager().connected_clients.len() {
        take_a_seat(game, &mut data, seat, is_private)?;
    }
    for _ in 0..data.u16()? {
        put_a_weapon_there(game, &mut data)?;
    }
    let options = data.up_to(BYTES_OF_THE_OPTIONS);
    if is_private {
        game.network_options_changed(options).ok_or(Thrown::IndexOutOfRange)?;
    }
    game.network_map_changed(*options.first().ok_or(Thrown::IndexOutOfRange)?);
    let maps = custom_maps(game, &mut data)?;
    let then = AfterTheDownload::SpawnPlayer { starts_the_match: !is_in_lobby };
    let needs_to_download_maps = !maps.is_empty() && game.new_map_cycle_loaded(&maps, then);
    game.manager().local_player_index = player_index;
    if !needs_to_download_maps {
        game.manager().request_spawn_player(is_in_lobby)?;
    }
    if is_in_lobby {
        welcome_to_the_room(game, is_private);
    } else if !needs_to_download_maps {
        let map = game.last_map_number();
        game.start_match_without_a_flight(map);
    }
    let manager = game.manager();
    manager.has_been_initialized_from_server = true;
    manager.packet_handler.pause_traffic = false;
    game.go_back();
    if !needs_to_download_maps {
        game.stop_loading();
    }
    Ok(())
}

fn welcome_to_the_room(game: &mut impl Elsewhere, is_private: bool) {
    let manager = game.manager();
    let is_there = |client: &&ConnectedClientData| manager.is_on_sockets || client.client_id.is_valid();
    let clients = manager.connected_clients.iter().flatten();
    let there: Vec<usize> = clients.filter(is_there).filter_map(|client| client.player_object).collect();
    for player in there {
        network_player::set_active(game, player, true);
    }
    game.let_the_text_stay();
    if is_private {
        game.set_lever_active();
    }
}

pub fn add_client_to_list(
    game: &mut impl Elsewhere,
    client: SteamId,
    send_callback: bool,
    guest: bool,
) -> Result<(), Thrown> {
    const ACCEPTED: u8 = 1;
    let manager = game.manager();
    let is_here = |own: &ConnectedClientData| own.client_id == client;
    if !guest && manager.connected_clients.iter().flatten().any(is_here) {
        return Ok(());
    }
    let is_free =
        |own: &Option<ConnectedClientData>| own.as_ref().is_none_or(|client| client.client_id == SteamId::UNASSIGNED);
    let Some(seat) = manager.connected_clients.iter().position(is_free) else { return Ok(()) };
    let mut data = Writer::default();
    data.u8(seat as u8);
    if manager.is_on_sockets {
        data.i32(manager.packet_handler.sockets.current_mtu(client)?).u32(0);
    } else {
        data.u64(client.0);
    }
    manager.send_message_to_all_clients(&data.finish(), MsgType::CLIENT_JOINED, true, None, Way::default());
    manager.connected_clients[seat] = Some(if manager.is_on_sockets {
        ConnectedClientData::over_a_socket(client, sockets::PLAYER_NAME.into())
    } else {
        ConnectedClientData::new(client)
    });
    if send_callback {
        let data = get_status_data(game, &[ACCEPTED, seat as u8])?;
        game.manager().tell(client, &data, MsgType::CLIENT_INIT, Way::default())?;
    }
    Ok(())
}

pub fn get_status_data(game: &mut impl Elsewhere, prefix: &[u8]) -> Result<Vec<u8>, Thrown> {
    const BYTES_PER_SEAT: usize = 60;
    const BYTES_PER_WEAPON: usize = 5;
    const BYTES_OF_THE_MAPS_HEAD: usize = 5;
    const BYTES_OF_A_MAPS_NUMBER: usize = 4;
    const BYTES_OF_A_COUNT: usize = 2;
    let is_on_sockets = game.manager().is_on_sockets;
    let mut data = Writer::default();
    data.bytes(prefix);
    let bytes_of_the_map = if is_on_sockets {
        BYTES_OF_A_MAPS_NUMBER
    } else {
        let map = game.last_map_number();
        data.u8(map.map_type).u32(map.map_data.len() as u32).bytes(&map.map_data);
        BYTES_OF_THE_MAPS_HEAD + map.map_data.len()
    };
    let seats = game.manager().connected_clients.len();
    for seat in 0..seats {
        write_a_seat(game, &mut data, seat)?;
    }
    let weapons: Vec<(u16, Shared)> = game.manager().spawned_weapons.iter().collect();
    data.u16(weapons.len() as u16);
    for (number, weapon) in &weapons {
        match game.find_weapon_id(*weapon) {
            Some(weapon_id) => data.u16(*number).u16(game.sync_index_of(*weapon)).u8(weapon_id),
            None => data.u16(NO_NUMBER),
        };
    }
    let options = game.options_data();
    data.bytes(&options);
    let bytes_of_the_custom_maps = if is_on_sockets {
        let maps = maps_of_the_cycle(&game.all_custom_maps_active());
        data.bytes(&maps);
        maps.len()
    } else {
        0
    };
    let mut data = data.finish();
    let bytes_of_the_weapons = BYTES_OF_A_COUNT + BYTES_PER_WEAPON * weapons.len();
    let bytes_of_the_rest = options.len() + bytes_of_the_custom_maps;
    data.resize(prefix.len() + bytes_of_the_map + BYTES_PER_SEAT * seats + bytes_of_the_weapons + bytes_of_the_rest, 0);
    Ok(data)
}

fn write_a_seat(game: &mut impl Elsewhere, data: &mut Writer, seat: usize) -> Result<(), Thrown> {
    let manager = game.manager();
    let client = manager.connected_clients[seat].as_ref();
    let (client, player) = client.map(|client| (client.client_id, client.player_object)).unwrap_or_default();
    if manager.is_on_sockets {
        data.i32(manager.packet_handler.sockets.current_mtu(client)?);
    } else {
        data.u64(client.0);
    }
    if let Some(player) = player.filter(|_| client != SteamId::UNASSIGNED) {
        write_stats(data, &game.stats_of(player));
    }
    Ok(())
}

fn write_stats(data: &mut Writer, stats: &CharacterStats) {
    let CharacterStats {
        wins,
        kills,
        deaths,
        suicides,
        falls,
        crown_steals,
        bullets_hit,
        bullets_missed,
        bullets_shot,
        blocks,
        punches_landed,
        weapons_picked_up,
        weapons_thrown,
    } = *stats;
    data.u32(wins).u32(kills).u32(deaths).u32(suicides).u32(falls).u32(crown_steals);
    data.u32(bullets_hit).u32(bullets_missed).u32(bullets_shot).u32(blocks).u32(punches_landed);
    data.u32(weapons_picked_up).u32(weapons_thrown);
}

pub fn on_player_requesting_index(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    const REFUSED: u8 = 0;
    let mut request = BinaryReader::new(data);
    let (client, players) = (SteamId(request.u64()?), usize::from(request.u8()?.clamp(1, 4)));
    let manager = game.manager();
    if manager.get_connected_players() + players > manager.connected_clients.len() {
        manager.send_to(client, &[REFUSED], MsgType::CLIENT_INIT);
        return Ok(());
    }
    if manager.is_on_sockets {
        return Ok(());
    }
    for player in 1..=players {
        add_client_to_list(game, client, player == players, player > 1)?;
    }
    Ok(())
}

pub fn go_on(game: &mut impl Elsewhere, delta_time: f32) {
    let manager = game.manager();
    (manager.time, manager.delta_time) = (manager.time + delta_time, delta_time);
    for routine in std::mem::take(&mut manager.routines) {
        let now = game.manager().time;
        match routine {
            Routine::TimeOutIfNotAccepted { max_out, time } => {
                if game.manager().has_been_accepted_from_server {
                    continue;
                }
                if now < max_out { wait_to_be_accepted(game.manager(), max_out, time) } else { try_reconnect(game) }
            }
            Routine::TimeOutIfNotInitialized { max_out } => {
                if game.manager().has_been_initialized_from_server {
                    continue;
                }
                if now < max_out { game.manager().routines.push(routine) } else { try_reconnect(game) }
            }
            Routine::HostInit { until, .. } | Routine::InitDataFromServer { until, .. } if now < until => {
                game.manager().routines.push(routine);
            }
            Routine::HostInit { box_is_closed: false, .. } => {
                game.load_for_seconds(SECONDS_OF_THE_CLOSING_BOX);
                let until = now + SECONDS_UNDER_THE_LOADING_SCREEN;
                game.manager().routines.push(Routine::HostInit { until, box_is_closed: true });
            }
            Routine::InitDataFromServer { box_is_closed: false, data, .. } => {
                game.load_for_seconds(SECONDS_OF_THE_CLOSING_BOX);
                let until = now + SECONDS_UNDER_THE_LOADING_SCREEN;
                game.manager().routines.push(Routine::InitDataFromServer { until, box_is_closed: true, data });
            }
            Routine::HostInit { .. } => _ = become_the_host(game),
            Routine::InitDataFromServer { data, .. } => _ = init_data_from_server_recieved(game, &data),
        }
    }
}
