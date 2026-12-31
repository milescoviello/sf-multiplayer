use sf_protocol::SteamId;

use crate::multiplayer_manager::MOST_PLAYERS;
use crate::multiplayer_manager::elsewhere::{ConnectionErrorType, Elsewhere};
use crate::multiplayer_manager::leaving::{on_disconnected, on_player_left, on_socket_server_created};
use crate::steam::{LobbyDistanceFilter, LobbyType, Steam, SteamRequest};

pub const LOBBY_TYPE_KEY: &str = "LobbyType";
pub const VERSION_KEY: &str = "Version";
pub const VERSION_VALUE: &str = "25";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionType {
    #[default]
    Quickmatch,
    Specific,
}

#[derive(Clone, Debug, Default)]
pub struct MatchmakingHandler {
    pub lobby: SteamId,
    pub lobby_type: LobbyType,
    pub current_distance_filter: LobbyDistanceFilter,
    pub current_connection_type: ConnectionType,
    pub has_tried_joining_online: bool,
    pub is_network_match: bool,
    pub running_on_sockets: bool,
    pub(crate) hears_steam: bool,
    number_of_failed_attempts: u32,
    banned_lobbies: Vec<SteamId>,
}

impl MatchmakingHandler {
    pub fn is_inside_lobby(&self) -> bool {
        self.lobby.is_valid() && self.lobby.is_lobby()
    }

    pub fn is_host(&self, steam: &Steam) -> bool {
        self.is_inside_lobby() && steam.lobby_owner == steam.own
    }

    pub fn awake(&mut self) {
        self.current_distance_filter = LobbyDistanceFilter::Close;
    }

    pub fn on_enable(&mut self, steam: &Steam) {
        self.hears_steam = steam.is_initialized;
    }

    pub fn on_lobby_created(&mut self, current_lobby: SteamId) {
        self.lobby = current_lobby;
    }

    pub fn client_init_lobby_and_owner(&mut self, lobby: SteamId) {
        self.lobby = lobby;
    }

    pub fn get_value_from_lobby<'a>(&self, steam: &'a Steam, key: &str) -> &'a str {
        steam.get_lobby_data(self.lobby, key)
    }

    pub fn is_user_inside_my_lobby(steam: &Steam, requestee: SteamId) -> bool {
        steam.lobby_members.iter().take(steam.lobby_member_limit).any(|member| *member == requestee)
    }
}

pub fn create_steam_lobby(game: &mut impl Elsewhere, max_players: usize, private_lobby: bool) {
    if game.manager().matchmaking_handler.running_on_sockets {
        if game.manager().packet_handler.sockets.host_server() {
            on_socket_server_created(game);
        }
        return;
    }
    if !game.manager().steam.is_initialized {
        game.load_then_fail(ConnectionErrorType::SteamNotInit, String::new());
        return;
    }
    let lobby_type = if private_lobby { LobbyType::FriendsOnly } else { LobbyType::Public };
    set_new_lobby_type(game, lobby_type);
    game.ask_steam(SteamRequest::CreateLobby { lobby_type, max_players });
}

pub fn set_new_lobby_type(game: &mut impl Elsewhere, lobby_type: LobbyType) {
    game.manager().matchmaking_handler.lobby_type = lobby_type;
    if lobby_type == LobbyType::Public {
        game.default_settings();
    }
}

pub fn join_random_server(game: &mut impl Elsewhere) {
    let manager = game.manager();
    if manager.matchmaking_handler.running_on_sockets {
        join_default_socket_server(game);
        return;
    }
    if !manager.steam.is_initialized {
        game.load_then_fail(ConnectionErrorType::SteamNotInit, String::new());
        return;
    }
    let own = &mut manager.matchmaking_handler;
    own.current_connection_type = ConnectionType::Quickmatch;
    let as_far_as = own.current_distance_filter;
    game.ask_steam(SteamRequest::AddRequestLobbyListDistanceFilter(as_far_as));
    game.ask_steam(SteamRequest::RequestLobbyList);
}

fn join_default_socket_server(game: &mut impl Elsewhere) {
    game.manager().packet_handler.sockets.join_server();
}

pub fn on_random_server_join_failed(game: &mut impl Elsewhere) {
    let filter = &mut game.manager().matchmaking_handler.current_distance_filter;
    if *filter < LobbyDistanceFilter::Default {
        *filter = LobbyDistanceFilter::Default;
        join_random_server(game);
    } else {
        *filter = LobbyDistanceFilter::Close;
        create_steam_lobby(game, MOST_PLAYERS, false);
    }
}

pub fn on_random_server_joined(game: &mut impl Elsewhere, io_failure: bool) {
    if io_failure {
        return;
    }
    let manager = game.manager();
    let steam = &manager.steam;
    let is_like_ours = |lobby: &SteamId| steam.get_lobby_data(*lobby, VERSION_KEY) == VERSION_VALUE;
    let mut lobbies: Vec<SteamId> = steam.lobbies_found.iter().copied().filter(is_like_ours).collect();
    for banned in &manager.matchmaking_handler.banned_lobbies {
        if let Some(place) = lobbies.iter().position(|lobby| lobby == banned) {
            lobbies.remove(place);
        }
    }
    if lobbies.is_empty() {
        on_random_server_join_failed(game);
        return;
    }
    let index = game.random_range(0, lobbies.len() as i32);
    join_server(game, lobbies[index as usize]);
}

pub fn join_server(game: &mut impl Elsewhere, lobby: SteamId) {
    let is_outside = !game.manager().matchmaking_handler.is_inside_lobby();
    disconnect(game, is_outside);
    game.ask_steam(SteamRequest::JoinLobby(lobby));
    game.manager().matchmaking_handler.has_tried_joining_online = true;
}

pub fn join_specific_server(game: &mut impl Elsewhere, lobby: SteamId) {
    game.manager().matchmaking_handler.current_connection_type = ConnectionType::Specific;
    join_server(game, lobby);
}

pub fn disconnect(game: &mut impl Elsewhere, show_screen: bool) -> bool {
    if !game.manager().matchmaking_handler.is_inside_lobby() {
        return false;
    }
    if game.manager().is_on_sockets {
        // The lobby knows only the manager for Steam, which has nobody then.
        game.save_devices_for_next_game(&[None; MOST_PLAYERS]);
    } else {
        on_disconnected(game);
    }
    let lobby = std::mem::take(&mut game.manager().matchmaking_handler.lobby);
    game.ask_steam(SteamRequest::LeaveLobby(lobby));
    if show_screen {
        game.restart_game();
    }
    show_screen
}

pub fn try_reconnect(game: &mut impl Elsewhere) {
    const FAILED_ATTEMPTS_UNTIL_EXIT: u32 = 10;
    let own = &mut game.manager().matchmaking_handler;
    let lobby = own.lobby;
    if own.number_of_failed_attempts >= FAILED_ATTEMPTS_UNTIL_EXIT
        || own.current_connection_type == ConnectionType::Specific
    {
        game.load_then_fail(ConnectionErrorType::NoConnectionToHost, String::new());
        let own = &mut game.manager().matchmaking_handler;
        own.number_of_failed_attempts = 0;
        own.banned_lobbies.clear();
        return;
    }
    disconnect(game, false);
    let own = &mut game.manager().matchmaking_handler;
    own.number_of_failed_attempts += 1;
    own.banned_lobbies.push(lobby);
    join_random_server(game);
}

pub fn on_lobby_chat_update(game: &mut impl Elsewhere, user: SteamId, change: u32) {
    const ENTERED: u32 = 1;
    const LEFT: u32 = 2;
    const DISCONNECTED: u32 = 4;
    const BANNED: u32 = 16;
    match change {
        ENTERED => game.manager().on_player_joined(user),
        LEFT | DISCONNECTED | BANNED => on_player_left(game, user),
        _ => {}
    }
}

pub fn on_lobby_join_request(game: &mut impl Elsewhere, lobby: SteamId) {
    game.start_loading_at_a_box();
    join_specific_server(game, lobby);
}

pub fn set_lobby_joinable(game: &mut impl Elsewhere) {
    let lobby = game.manager().matchmaking_handler.lobby;
    game.ask_steam(SteamRequest::SetLobbyJoinable { lobby, is_joinable: true });
}

pub fn change_lobby_type(game: &mut impl Elsewhere, lobby_type: LobbyType) {
    let lobby = game.manager().matchmaking_handler.lobby;
    game.ask_steam(SteamRequest::SetLobbyType { lobby, lobby_type });
}
