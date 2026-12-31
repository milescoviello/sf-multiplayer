use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, SteamId};

use super::MultiplayerManager;
use crate::callback::Thrown;
use crate::map_wrapper::MapWrapper;
use crate::p2p_package_handler::Way;

impl MultiplayerManager {
    pub(crate) fn send_to(&mut self, user: SteamId, data: &[u8], kind: MsgType) {
        self.packet_handler.send_p2p_packet_to_user(&self.steam, user, data, kind, Way::default());
    }

    pub(super) fn tell(&mut self, client: SteamId, data: &[u8], kind: MsgType, way: Way) -> Result<(), Thrown> {
        if self.is_on_sockets {
            return self.packet_handler.send_p2p_packet_to_connection(&self.steam, client, data, kind, way.channel);
        }
        self.packet_handler.send_p2p_packet_to_user(&self.steam, client, data, kind, way);
        Ok(())
    }

    pub(crate) fn send_to_server(&mut self, data: &[u8], kind: MsgType) {
        self.packet_handler.send_p2p_packet_to_server(&self.steam, data, kind, None);
    }

    pub fn send_message_to_all_clients(
        &mut self,
        data: &[u8],
        kind: MsgType,
        ignore_server: bool,
        ignore_user: Option<SteamId>,
        way: Way,
    ) {
        let mut told: Vec<SteamId> = Vec::new();
        for client in self.assigned() {
            let is_left_out = ignore_server && client.client_id == self.server_id()
                || ignore_user.is_some_and(|user| user == client.client_id);
            if !is_left_out && !told.contains(&client.client_id) {
                told.push(client.client_id);
            }
        }
        for user in told {
            self.tell(user, data, kind, way).expect("a client is connected");
        }
    }

    fn left_out(&self, seat: Option<usize>) -> Result<Option<SteamId>, Thrown> {
        seat.filter(|_| !self.is_on_sockets).map(|seat| self.client_in(seat)).transpose()
    }

    pub fn on_player_moved(&mut self, data: &[u8], channel: u8, index_ignore: Option<usize>) -> Result<(), Thrown> {
        let (left_out, way) = (self.left_out(index_ignore)?, Way::without_delay_on(channel));
        self.send_message_to_all_clients(data, MsgType::PLAYER_UPDATE, false, left_out, way);
        Ok(())
    }

    pub fn on_player_talked(&mut self, data: &[u8], channel: u8, seat: usize) -> Result<(), Thrown> {
        let (left_out, way) = (Some(self.client_in(seat)?), Way::reliable_on(channel));
        self.send_message_to_all_clients(data, MsgType::PLAYER_TALKED, false, left_out, way);
        Ok(())
    }

    pub fn on_player_fall_out(&mut self, data: &[u8], channel: u8, ignore: Option<usize>) -> Result<(), Thrown> {
        let (left_out, way) = (self.left_out(ignore)?, Way::reliable_on(channel));
        self.send_message_to_all_clients(data, MsgType::PLAYER_FALL_OUT, false, left_out, way);
        Ok(())
    }

    pub fn on_player_took_damage(&mut self, data: &[u8], channel: u8, seat: usize) -> Result<(), Thrown> {
        let who = self.client_in(seat)?;
        let left_out = self.is_on_sockets.then_some(who);
        let way = Way::reliable_on(channel);
        self.send_message_to_all_clients(data, MsgType::PLAYER_TOOK_DAMAGE, false, left_out, way);
        Ok(())
    }

    fn tell_the_others(&mut self, data: &[u8], channel: u8, kind: MsgType) {
        let own = (!self.is_on_sockets).then_some(self.steam.own);
        self.send_message_to_all_clients(data, kind, false, own, Way::reliable_on(channel));
    }

    pub fn on_player_added_force(&mut self, data: &[u8], channel: u8) {
        self.tell_the_others(data, channel, MsgType::PLAYER_FORCE_ADDED);
    }

    pub fn on_player_added_lava_force(&mut self, data: &[u8], channel: u8) {
        self.tell_the_others(data, channel, MsgType::PLAYER_LAVA_FORCE_ADDED);
    }

    pub fn on_player_blocked_added_force(&mut self, data: &[u8], channel: u8) {
        self.tell_the_others(data, channel, MsgType::PLAYER_FORCE_ADDED_AND_BLOCK);
    }

    pub fn on_player_won_with_ricochet(&mut self, data: &[u8], channel: u8) {
        let way = Way::reliable_on(channel);
        self.send_message_to_all_clients(data, MsgType::PLAYER_WON_WITH_RICOCHET, false, None, way);
    }

    pub fn on_object_moved(&mut self, data: &[u8], channel: u8) {
        let way = Way::without_delay_on(channel);
        self.send_message_to_all_clients(data, MsgType::OBJECT_UPDATE, true, None, way);
    }

    pub fn on_destructible_destroyed(&mut self, data: &[u8], channel: u8) {
        let way = Way::reliable_on(channel);
        self.send_message_to_all_clients(data, MsgType::OBJECT_DESTRUCTION_COLLISION, true, None, way);
    }

    pub fn send_object_hello(&mut self, data: &[u8], channel: u8) {
        let way = Way::reliable_on(channel);
        self.send_message_to_all_clients(data, MsgType::OBJECT_HELLO, true, None, way);
    }

    pub fn sync_object_hello(&mut self, data: &[u8], channel: u8) {
        let way = Some(Way::reliable_on(channel));
        self.packet_handler.send_p2p_packet_to_server(&self.steam, data, MsgType::OBJECT_HELLO, way);
    }

    pub fn options_changed(&mut self, options_data: &[u8]) {
        self.send_message_to_all_clients(options_data, MsgType::OPTIONS_CHANGED, true, None, Way::default());
    }

    pub fn send_map_info(&mut self, data: &[u8]) {
        self.send_message_to_all_clients(data, MsgType::MAP_INFO, false, None, Way::default());
    }

    pub fn sync_map_data(&mut self, [y, z]: [f32; 2], state: &[u8]) {
        let mut data = Writer::default();
        data.f32(y).f32(z).bytes(state);
        self.send_message_to_all_clients(&data.finish(), MsgType::MAP_INFO_SYNC, true, None, Way::default());
    }

    pub fn change_map(&mut self, next_level: &MapWrapper, index_of_winner: u8) {
        if !self.is_server() {
            return;
        }
        self.un_ready_all_players();
        let mut data = Writer::default();
        data.u8(index_of_winner).u8(next_level.map_type).bytes(&next_level.map_data);
        self.send_message_to_all_clients(&data.finish(), MsgType::MAP_CHANGE, false, None, Way::default());
    }

    pub fn invoke_destruction_event(&mut self, [y, z]: [f32; 2]) {
        let mut data = Writer::default();
        data.f32(y).f32(z);
        let (data, kind) = (data.finish(), MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT);
        if self.is_server() {
            self.send_message_to_all_clients(&data, kind, false, None, Way::default());
        } else {
            self.send_to_server(&data, kind);
        }
    }
}
