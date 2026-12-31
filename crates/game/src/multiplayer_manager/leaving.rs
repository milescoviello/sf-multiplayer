use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, SteamId};

use super::elsewhere::{AfterTheDownload, ConnectionErrorType, Elsewhere};
use super::joining::on_scene_started;
use super::{MOST_PLAYERS, sockets};
use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::map_wrapper::MapWrapper;
use crate::matchmaking_handler::{
    LOBBY_TYPE_KEY, MatchmakingHandler, VERSION_KEY, VERSION_VALUE, disconnect, set_new_lobby_type,
};
use crate::network_syncable_object::update_host;
use crate::p2p_package_handler::Way;
use crate::steam::{LobbyType, SteamRequest};

pub fn remove_client_from_list(game: &mut impl Elsewhere, client: SteamId) -> bool {
    let mut is_removed = false;
    for seat in (0..game.manager().connected_clients.len()).rev() {
        let manager = game.manager();
        let Some(own) = manager.connected_clients[seat].as_mut().filter(|own| own.client_id == client) else {
            continue;
        };
        own.client_id = SteamId::UNASSIGNED;
        if let Some(player) = manager.players.get(seat).copied().flatten() {
            game.kill_player(player);
            game.manager().players[seat] = None;
        }
        let client = game.manager().connected_clients[seat].as_mut();
        if let Some(player) = client.and_then(|client| client.player_object.take()) {
            game.destroy_player(player);
        }
        is_removed = true;
    }
    if !game.manager().is_on_sockets {
        game.refresh_win_texts();
    }
    is_removed
}

pub fn on_player_left(game: &mut impl Elsewhere, user: SteamId) {
    if game.manager().is_on_sockets {
        return;
    }
    remove_client_from_list(game, user);
    game.ask_steam(SteamRequest::CloseP2PSessionWithUser(user));
    if !game.manager().is_server() {
        return;
    }
    if !game.is_in_fight() {
        game.manager().check_ready_players();
    }
    if game.manager().spawned_syncable_objects.iter().next().is_some() {
        update_host(game);
    }
    send_custom_maps_cycle_to_clients(game);
}

pub fn send_custom_maps_cycle_to_clients(game: &mut impl Elsewhere) {
    let maps = game.all_custom_maps_active();
    if maps.is_empty() {
        return;
    }
    let (data, kind) = (maps_of_the_cycle(&maps), MsgType::WORKSHOP_MAPS_LOADED);
    game.manager().send_message_to_all_clients(&data, kind, true, None, Way::default());
}

pub(super) fn maps_of_the_cycle(maps: &[u64]) -> Vec<u8> {
    let mut data = Writer::default();
    data.u16(maps.len() as u16);
    for map in maps {
        data.u64(*map);
    }
    data.finish()
}

pub fn on_new_workshop_maps_recieved(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    let maps = BinaryReader::new(data).maps()?;
    if !maps.is_empty() {
        game.new_map_cycle_loaded(&maps, AfterTheDownload::Nothing);
    }
    Ok(())
}

pub fn on_map_changed(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    const CUSTOM_LOCAL: u8 = 1;
    const CUSTOM_ONLINE: u8 = 2;
    let manager = game.manager();
    manager.clear_weapons();
    manager.clear_destructible_pieces();
    manager.clear_syncable_objects();
    manager.clear_map_data_objects();
    if manager.is_on_sockets {
        return sockets::take_the_time_of_the_change(manager, data);
    }
    game.begin_to_load_a_map();
    let [winner, map_type, map_data @ ..] = data else { return Err(Thrown::EndOfTheMessage) };
    match *map_type {
        CUSTOM_LOCAL => return Err(Thrown::Fail),
        CUSTOM_ONLINE => {
            let map = map_data.first_chunk().ok_or(Thrown::WrongArgument)?;
            game.new_map_cycle_loaded(&[u64::from_le_bytes(*map)], AfterTheDownload::LoadMap);
        }
        _ => {}
    }
    let map = MapWrapper { map_type: *map_type, map_data: map_data.to_vec() };
    game.network_all_players_died_but_one(map, *winner);
    check_for_disconnected_players(game);
    let manager = game.manager();
    manager.last_time_stamp = manager.steam.server_real_time;
    Ok(())
}

pub fn check_for_disconnected_players(game: &mut impl Elsewhere) {
    if game.manager().is_on_sockets {
        return;
    }
    for seat in 0..game.manager().connected_clients.len() {
        let manager = game.manager();
        let client = manager.client_in(seat).ok().filter(|client| *client != SteamId::UNASSIGNED);
        if let Some(client) =
            client.filter(|client| !MatchmakingHandler::is_user_inside_my_lobby(&manager.steam, *client))
        {
            remove_client_from_list(game, client);
        }
    }
}

pub fn on_disconnected(game: &mut impl Elsewhere) {
    let manager = game.manager();
    manager.has_been_accepted_from_server = false;
    let clients = std::mem::replace(&mut manager.connected_clients, vec![None; MOST_PLAYERS]);
    let players = manager.players.clone();
    for client in clients.into_iter().flatten() {
        if client.client_id.is_valid() {
            game.ask_steam(SteamRequest::CloseP2PSessionWithUser(client.client_id));
        }
        if let Some(player) = client.player_object {
            game.destroy_player(player);
        }
    }
    game.save_devices_for_next_game(&players);
}

pub fn on_kicked(game: &mut impl Elsewhere) {
    if !game.manager().is_server() {
        disconnect(game, true);
    }
}

pub fn on_server_joined(game: &mut impl Elsewhere, io_failure: bool, lobby: SteamId) {
    if io_failure {
        return;
    }
    let version = game.manager().steam.get_lobby_data(lobby, VERSION_KEY);
    if version != VERSION_VALUE {
        let extra = format!("Host: {version} Your: {VERSION_VALUE}");
        game.load_then_fail(ConnectionErrorType::InvalidVersion, extra);
        return;
    }
    let manager = game.manager();
    manager.matchmaking_handler.client_init_lobby_and_owner(lobby);
    let Some(lobby_type) = LobbyType::with_name(manager.steam.get_lobby_data(lobby, LOBBY_TYPE_KEY)) else { return };
    set_new_lobby_type(game, lobby_type);
    let manager = game.manager();
    for member in manager.steam.lobby_members.clone() {
        manager.send_to(member, &[], MsgType::PING);
    }
    on_scene_started(game);
}

pub fn on_server_created(game: &mut impl Elsewhere, io_failure: bool, result: u32, lobby: SteamId) {
    const OK: u32 = 1;
    const NO_CONNECTION: u32 = 3;
    const TIMEOUT: u32 = 16;
    if io_failure {
        return;
    }
    if result != OK {
        let error = match result {
            NO_CONNECTION => ConnectionErrorType::NoConnection,
            TIMEOUT => ConnectionErrorType::TimeOut,
            _ => ConnectionErrorType::Unknown,
        };
        game.load_then_fail(error, String::new());
        return;
    }
    let lobby_type = game.manager().matchmaking_handler.lobby_type.name();
    game.ask_steam(SteamRequest::SetLobbyData { lobby, key: LOBBY_TYPE_KEY, value: lobby_type });
    game.ask_steam(SteamRequest::SetLobbyData { lobby, key: VERSION_KEY, value: VERSION_VALUE });
    game.ask_steam(SteamRequest::SetLobbyJoinable { lobby, is_joinable: false });
    game.manager().matchmaking_handler.client_init_lobby_and_owner(lobby);
    on_socket_server_created(game);
}

pub fn on_socket_server_created(game: &mut impl Elsewhere) {
    game.manager().has_been_initialized_from_server = true;
    on_scene_started(game);
}

pub fn on_socket_server_joined(game: &mut impl Elsewhere) {
    set_new_lobby_type(game, LobbyType::Public);
    on_scene_started(game);
}
