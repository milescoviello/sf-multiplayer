use sf_protocol::p2p::{OutgoingPacket, SendMethod, channel_for_msg_type, write_message};
use sf_protocol::{MsgType, SteamId};

use crate::ping_handler::PingHandler;
use crate::steam::Steam;

#[derive(Clone, Debug, Default)]
pub struct P2PPackageHandler {
    pub outbox: Vec<OutgoingPacket>,
    pub ping_handler: PingHandler,
    pub unscaled_time: f32,
    pub pause_traffic: bool,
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
    pub fn send_p2p_packet_to_user(&mut self, steam: &Steam, user: SteamId, data: &[u8], kind: MsgType, way: Way) {
        let bytes = write_message(data, kind, steam.server_real_time);
        self.outbox.push(OutgoingPacket { remote: user.0, channel: way.channel, method: way.method, bytes });
        if kind == MsgType::PING {
            self.ping_handler.add_ping_message(user, data, self.unscaled_time);
        }
    }

    pub fn send_p2p_packet_to_server(&mut self, steam: &Steam, data: &[u8], kind: MsgType, way: Option<Way>) {
        let Some(way) = way.or_else(|| channel_for_msg_type(kind).ok().map(Way::reliable_on)) else { return };
        self.send_p2p_packet_to_user(steam, steam.lobby_owner, data, kind, way);
    }
}
