use std::collections::{BTreeMap, VecDeque};

use sf_protocol::p2p::{OutgoingPacket, SendMethod, channel_for_msg_type, read_message, write_message};
use sf_protocol::{MsgType, SteamId};

use crate::callback::Thrown;
use crate::match_making_handler_sockets::{MatchMakingHandlerSockets, on_connected_message_recieved};
use crate::matchmaking_handler::MatchmakingHandler;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::multiplayer_manager::{arriving, clients, joining, leaving};
use crate::net_peer::NetIncomingMessage;
use crate::p2p_statistics::P2PStatistics;
use crate::ping_handler::PingHandler;
use crate::steam::{Steam, SteamRequest};

#[derive(Clone, Debug, Default)]
pub struct P2PPackageHandler {
    pub inbox: BTreeMap<u8, VecDeque<(SteamId, Vec<u8>)>>,
    pub outbox: Vec<OutgoingPacket>,
    pub sockets: MatchMakingHandlerSockets,
    pub ping_handler: PingHandler,
    pub statistics: P2PStatistics,
    pub unscaled_time: f32,
    pub pause_traffic: bool,
    pub has_handler: bool,
    pub(crate) hears_steam: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Way {
    pub method: SendMethod,
    pub channel: u8,
}

impl Way {
    pub fn reliable_on(channel: u8) -> Self {
        Self { method: SendMethod::Reliable, channel }
    }

    pub fn without_delay_on(channel: u8) -> Self {
        Self { method: SendMethod::UnreliableNoDelay, channel }
    }
}

impl P2PPackageHandler {
    pub fn init(&mut self) {
        self.has_handler = true;
    }

    pub fn on_enable(&mut self, steam: &Steam) {
        self.hears_steam = steam.is_initialized;
    }

    pub fn pause_network_traffic(&mut self) {
        self.pause_traffic = true;
    }

    pub fn resume_network_traffic(&mut self) {
        self.pause_traffic = false;
    }

    pub fn send_p2p_packet_to_user(&mut self, steam: &Steam, user: SteamId, data: &[u8], kind: MsgType, way: Way) {
        let bytes = write_message(data, kind, steam.server_real_time);
        self.statistics.bytes_was_sent(bytes.len() as u32, kind);
        self.outbox.push(OutgoingPacket { remote: user.0, channel: way.channel, method: way.method, bytes });
        if kind == MsgType::PING {
            self.ping_handler.add_ping_message(user, data, self.unscaled_time);
        }
    }

    pub fn send_p2p_packet_to_connection(
        &mut self,
        steam: &Steam,
        user: SteamId,
        data: &[u8],
        kind: MsgType,
        channel: u8,
    ) -> Result<(), Thrown> {
        self.sockets.send_socket_message(user, write_message(data, kind, steam.server_real_time), channel)
    }

    pub fn send_socket_p2p_packet_to_user(
        &mut self,
        user: SteamId,
        data: &[u8],
        kind: MsgType,
        channel: u8,
    ) -> Result<(), Thrown> {
        const NEVER_TOO_LATE: u32 = u32::MAX;
        self.sockets.send_socket_message(user, write_message(data, kind, NEVER_TOO_LATE), channel)
    }

    pub fn send_p2p_packet_to_server(&mut self, steam: &Steam, data: &[u8], kind: MsgType, way: Option<Way>) {
        let Some(way) = way.or_else(|| channel_for_msg_type(kind).ok().map(Way::reliable_on)) else { return };
        self.send_p2p_packet_to_user(steam, steam.lobby_owner, data, kind, way);
    }

    pub(crate) fn read_p2p_packet(&mut self, channel: u8) -> Option<(SteamId, Vec<u8>)> {
        self.inbox.get_mut(&channel)?.pop_front()
    }
}

pub fn update(game: &mut impl Elsewhere) -> Result<(), Thrown> {
    let manager = game.manager();
    if !manager.steam.is_initialized || manager.packet_handler.pause_traffic {
        return Ok(());
    }
    if !manager.matchmaking_handler.is_inside_lobby() || !manager.packet_handler.has_handler {
        check_for_packages_on_channel_in_main_menu(game, 0)?;
        check_for_packages_on_channel_in_main_menu(game, 1)
    } else {
        check_for_packages_on_channel(game, 1, true)?;
        check_for_packages_on_channel(game, 0, true)
    }
}

pub fn check_for_packages_on_channel_in_main_menu(game: &mut impl Elsewhere, channel: u8) -> Result<(), Thrown> {
    check_for_packages_on_channel(game, channel, false)
}

pub fn check_for_packages_on_channel(
    game: &mut impl Elsewhere,
    channel: u8,
    check_handler: bool,
) -> Result<(), Thrown> {
    let own = &game.manager().packet_handler;
    if (check_handler && !own.has_handler) || own.pause_traffic {
        return Ok(());
    }
    if game.manager().matchmaking_handler.running_on_sockets {
        return read_socket_messages(game);
    }
    while let Some((remote, raw_data)) = game.manager().packet_handler.read_p2p_packet(channel) {
        read_message_buffer(game, &raw_data, remote)?;
    }
    Ok(())
}

pub fn read_socket_messages(game: &mut impl Elsewhere) -> Result<(), Thrown> {
    const WHOEVER_IS_CONNECTED: SteamId = SteamId(1);
    while let Some(message) = game.manager().packet_handler.sockets.read_message()? {
        let sockets = &mut game.manager().packet_handler.sockets;
        match message {
            NetIncomingMessage::Data(data) => read_message_buffer(game, &data, WHOEVER_IS_CONNECTED)?,
            NetIncomingMessage::StatusChanged { connection, is_connected: true } => {
                on_connected_message_recieved(game, connection)?;
            }
            NetIncomingMessage::DiscoveryRequest { sender } => sockets.send_server_discovery_response(sender)?,
            NetIncomingMessage::DiscoveryResponse { sender } => sockets.join_server_at(sender)?,
            NetIncomingMessage::StatusChanged { .. } | NetIncomingMessage::ForTheLog => {}
        }
    }
    Ok(())
}

pub fn read_message_buffer(game: &mut impl Elsewhere, raw_data: &[u8], remote: SteamId) -> Result<(), Thrown> {
    let message = read_message(raw_data).ok_or(Thrown::EndOfTheMessage)?;
    let greets = matches!(message.kind, MsgType::CLIENT_INIT | MsgType::CLIENT_ACCEPTED);
    if !game.manager().has_been_initialized_from_server && !greets {
        return Ok(());
    }
    check_message_type(game, message.body, message.kind, remote)
}

pub fn check_message_type(
    game: &mut impl Elsewhere,
    data: &[u8],
    kind: MsgType,
    remote: SteamId,
) -> Result<(), Thrown> {
    match kind {
        MsgType::PING if data.is_empty() => {}
        MsgType::PING => game.manager().send_to(remote, data, MsgType::PING_RESPONSE),
        MsgType::PING_RESPONSE => game.manager().ping_message_recieved(remote, data),
        MsgType::CLIENT_JOINED => clients::on_client_joined(game, data)?,
        MsgType::CLIENT_INIT => joining::on_init_from_server(game, data),
        MsgType::CLIENT_REQUESTING_ACCEPTING => game.manager().send_to(remote, &[], MsgType::CLIENT_ACCEPTED),
        MsgType::CLIENT_ACCEPTED => joining::on_client_accepted_by_server(game)?,
        MsgType::CLIENT_REQUESTING_INDEX => joining::on_player_requesting_index(game, data)?,
        MsgType::CLIENT_REQUESTING_TO_SPAWN => {
            let is_in_lobby = game.is_in_lobby();
            game.manager().on_player_requesting_to_spawn(data, is_in_lobby);
        }
        MsgType::CLIENT_SPAWNED => arriving::on_player_spawned(game, data)?,
        MsgType::MAP_CHANGE => leaving::on_map_changed(game, data)?,
        MsgType::WEAPON_SPAWNED => arriving::on_weapon_spawned(game, data)?,
        MsgType::WEAPON_WAS_PICKED_UP => arriving::on_weapon_was_picked_up(game, data)?,
        MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP => game.manager().on_player_requesting_weapon_pick_up(data)?,
        MsgType::CLIENT_REQUEST_WEAPON_DROP => game.manager().on_player_requesting_weapon_drop(data),
        MsgType::WEAPON_DROPPED => arriving::on_weapon_dropped(game, data)?,
        MsgType::OBJECT_SPAWNED => arriving::on_object_spawned(game, data)?,
        MsgType::GROUND_WEAPONS_INIT => arriving::on_ground_weapons_init(game, data)?,
        MsgType::MAP_INFO => arriving::on_map_info_recieved(game, data),
        MsgType::MAP_INFO_SYNC => arriving::on_map_data_recieved(game, data)?,
        MsgType::WORKSHOP_MAPS_LOADED => leaving::on_new_workshop_maps_recieved(game, data)?,
        MsgType::OPTIONS_CHANGED => game.network_options_changed(data).ok_or(Thrown::EndOfTheMessage)?,
        MsgType::KICK_PLAYER => leaving::on_kicked(game),
        MsgType::CLIENT_READY_UP => {
            let is_in_fight = game.is_in_fight();
            game.manager().on_client_ready_up(data, is_in_fight)?;
        }
        MsgType::START_MATCH => joining::on_match_start(game),
        _ => return Err(Thrown::MessageIsNotSetUp(kind)),
    }
    Ok(())
}

pub fn on_p2p_session_request(game: &mut impl Elsewhere, remote: SteamId) {
    let manager = game.manager();
    if !manager.matchmaking_handler.is_inside_lobby()
        || !MatchmakingHandler::is_user_inside_my_lobby(&manager.steam, remote)
    {
        return;
    }
    let is_accepted = game.ask_steam(SteamRequest::AcceptP2PSessionWithUser(remote));
    game.ask_steam(SteamRequest::RequestUserInformation(remote));
    if is_accepted {
        game.manager().send_to(remote, &[], MsgType::PING);
    }
}
