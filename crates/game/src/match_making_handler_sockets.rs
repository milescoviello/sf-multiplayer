use std::net::SocketAddr;

use sf_protocol::{MsgType, SteamId};

use crate::callback::Thrown;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::multiplayer_manager::leaving::on_socket_server_joined;
use crate::net_peer::{NetIncomingMessage, NetPeer, NetRequest, PORT, PeerKind};
use crate::network_socket_server::NetworkSocketServer;

#[derive(Clone, Debug, Default)]
pub struct MatchMakingHandlerSockets {
    pub is_active: bool,
    pub is_server: bool,
    pub server: Option<NetworkSocketServer>,
    pub client: Option<NetPeer>,
}

impl MatchMakingHandlerSockets {
    pub fn awake(&mut self) {
        self.is_server = false;
    }

    fn peer(&mut self) -> Result<&mut NetPeer, Thrown> {
        let own = if self.is_server { self.server.as_mut().map(|own| &mut own.server) } else { self.client.as_mut() };
        own.ok_or(Thrown::NullReference)
    }

    pub fn host_server(&mut self) -> bool {
        (self.is_active, self.is_server) = (true, true);
        let own = self.server.insert(NetworkSocketServer::new());
        own.init();
        own.server.is_running
    }

    pub fn join_server(&mut self) {
        const HELLO: u8 = 1;
        (self.is_active, self.is_server) = (true, false);
        let own = self.client.insert(NetPeer::new(PeerKind::Client));
        own.start(None);
        own.discover_local_peers();
        own.connect("127.0.0.1", PORT, Some(vec![HELLO]));
    }

    pub fn join_server_at(&mut self, point: SocketAddr) -> Result<(), Thrown> {
        let own = self.client.as_mut().ok_or(Thrown::NullReference)?;
        own.connect(&point.ip().to_string(), point.port(), None);
        Ok(())
    }

    pub fn read_message(&mut self) -> Result<Option<NetIncomingMessage>, Thrown> {
        if self.is_active { Ok(self.peer()?.inbox.pop_front()) } else { Ok(None) }
    }

    pub fn send_server_discovery_response(&mut self, sender: SocketAddr) -> Result<(), Thrown> {
        self.server.as_mut().ok_or(Thrown::NullReference)?.send_server_discovery_response(sender);
        Ok(())
    }

    pub fn send_socket_message(&mut self, user: SteamId, data: Vec<u8>, channel: u8) -> Result<(), Thrown> {
        self.peer()?.send_message(user, data, channel)
    }

    pub(crate) fn current_mtu(&mut self, connection: SteamId) -> Result<i32, Thrown> {
        self.peer()?.current_mtus.get(&connection).copied().ok_or(Thrown::NullReference)
    }

    pub(crate) fn disconnect(&mut self, connection: SteamId, bye: &'static str) -> Result<(), Thrown> {
        self.peer()?.requests.push(NetRequest::Disconnect { connection, bye });
        Ok(())
    }
}

pub fn on_connected_message_recieved(game: &mut impl Elsewhere, connection: SteamId) -> Result<(), Thrown> {
    let packets = &mut game.manager().packet_handler;
    if packets.sockets.is_server {
        let greeting = packets.sockets.server.as_ref().ok_or(Thrown::NullReference)?.greeting();
        return packets.send_socket_p2p_packet_to_user(connection, &greeting, MsgType::PING, 0);
    }
    on_socket_server_joined(game);
    Ok(())
}
