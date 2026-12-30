use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, SteamId};

use super::MultiplayerManager;
use super::elsewhere::Elsewhere;
use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::connected_client_data::ConnectedClientData;
use crate::p2p_package_handler::Way;
use crate::steam::LobbyType;

pub const MAX_SECONDS_UNTIL_AUTO_START: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KickResponse {
    DidNotRecievePackages,
    IdleTooLong,
}

impl MultiplayerManager {
    pub fn is_server(&self) -> bool {
        self.matchmaking_handler.is_host(&self.steam)
    }

    pub fn is_allowed_to_change_options(&self) -> bool {
        self.is_server() && self.matchmaking_handler.lobby_type != LobbyType::Public
    }

    pub(super) fn assigned(&self) -> impl Iterator<Item = &ConnectedClientData> {
        self.connected_clients.iter().flatten().filter(|client| client.client_id != SteamId::UNASSIGNED)
    }

    pub(super) fn seats_here(&self) -> Vec<u8> {
        let seats = (0_u8..).zip(&self.connected_clients);
        let is_here = |client: &ConnectedClientData| client.controlled_locally(&self.steam);
        seats.filter(|(_, client)| client.as_ref().is_some_and(is_here)).map(|(seat, _)| seat).collect()
    }

    pub(super) fn client_id(&self, seat: usize) -> Option<SteamId> {
        self.connected_clients.get(seat)?.as_ref().map(|client| client.client_id)
    }

    pub fn get_players_in_lobby(&self, exclude_self: bool) -> i32 {
        let all = self.connected_clients.iter().flatten().filter(|client| client.client_id.is_valid()).count();
        all as i32 - i32::from(exclude_self)
    }

    pub fn get_connected_players(&self) -> usize {
        self.assigned().count()
    }

    pub fn un_ready_all_players(&mut self) {
        for client in self.connected_clients.iter_mut().flatten().filter(|client| client.client_id.is_valid()) {
            client.ready = false;
        }
    }

    pub fn ready_up(&mut self) {
        if !self.is_server() {
            let seats = self.seats_here();
            let mut data = vec![seats.len() as u8];
            data.extend(seats);
            self.send_to_server(&data, MsgType::CLIENT_READY_UP);
            return;
        }
        let steam = &self.steam;
        for client in self.connected_clients.iter_mut().flatten() {
            client.ready |= client.client_id.is_valid() && client.controlled_locally(steam);
        }
        self.check_ready_players();
    }

    pub fn check_ready_players(&mut self) {
        if self.assigned().all(|client| client.ready) {
            self.send_message_to_all_clients(&[], MsgType::START_MATCH, false, None, Way::default());
        }
    }

    pub fn on_client_ready_up(&mut self, data: &[u8], in_fight: bool) -> Result<(), Thrown> {
        let (count, seats) = data.split_first().ok_or(Thrown::IndexOutOfRange)?;
        for index in 0..usize::from(*count) {
            let seat = seats.get(index).ok_or(Thrown::IndexOutOfRange)?;
            let client = self.connected_clients.get_mut(usize::from(*seat)).ok_or(Thrown::IndexOutOfRange)?;
            client.as_mut().ok_or(Thrown::NullReference)?.ready = true;
        }
        if !in_fight {
            self.check_ready_players();
            return Ok(());
        }
        let seat = seats.first().ok_or(Thrown::IndexOutOfRange)?;
        let client = self.connected_clients.get(usize::from(*seat)).ok_or(Thrown::IndexOutOfRange)?;
        let client = client.as_ref().ok_or(Thrown::NullReference)?.client_id;
        self.send_to(client, &[], MsgType::START_MATCH);
        Ok(())
    }

    pub fn kick_player(&mut self, spawn_id: u16, response: KickResponse) {
        if !self.is_server() {
            return;
        }
        if let Some(client) = self.client_id(usize::from(spawn_id)) {
            self.send_to(client, &[response as u8], MsgType::KICK_PLAYER);
        }
    }

    pub fn on_player_joined(&mut self, user: SteamId) {
        self.send_to(user, &[], MsgType::PING);
    }

    pub fn request_player_index(&mut self, saved_devices: usize, players_alive: usize) {
        let players_here = if saved_devices > 0 { saved_devices } else { players_alive };
        let mut data = Writer::default();
        data.u64(self.steam.own.0).u8(players_here as u8);
        self.send_to(self.steam.lobby_owner, &data.finish(), MsgType::CLIENT_REQUESTING_INDEX);
    }

    pub fn update_ping_for_user(&mut self, user: SteamId, ping_in_ms: f32) {
        for client in self.connected_clients.iter_mut().flatten() {
            if client.client_id.is_valid() && client.client_id == user {
                client.update_ping(ping_in_ms);
            }
        }
    }

    pub fn ping_message_recieved(&mut self, user: SteamId, data: &[u8]) {
        let now = self.packet_handler.unscaled_time;
        if let Some(ping) = self.packet_handler.ping_handler.ping_message_recieved(user, data, now) {
            self.update_ping_for_user(user, ping);
        }
    }

    pub fn flush_channel(&mut self, channel: u8) {
        self.packet_handler.inbox.remove(&channel);
    }
}

pub fn on_client_joined(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let (seat, client) = (data.u8()?, data.u64()?);
    let place = game.manager().connected_clients.get_mut(usize::from(seat)).ok_or(Thrown::IndexOutOfRange)?;
    *place = Some(ConnectedClientData::new(SteamId(client)));
    ping_all_users(game);
    Ok(())
}

pub fn ping_all_users(game: &mut impl Elsewhere) {
    let manager = game.manager();
    let own = manager.steam.own;
    let all = manager.connected_clients.iter().flatten().map(|client| client.client_id);
    let others: Vec<SteamId> = all.filter(|client| client.is_valid() && *client != own).collect();
    for user in others {
        ping_user(game, user);
    }
}

pub fn ping_user(game: &mut impl Elsewhere, user: SteamId) {
    let identifier = game.random_range(i32::MIN, i32::MAX);
    game.manager().send_to(user, &identifier.to_le_bytes(), MsgType::PING);
}
