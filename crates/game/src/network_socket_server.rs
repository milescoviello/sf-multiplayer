use std::net::SocketAddr;

use crate::net_peer::{NetPeer, NetRequest, PORT, PeerKind, write_string};

#[derive(Clone, Debug)]
pub struct NetworkSocketServer {
    pub server: NetPeer,
}

impl NetworkSocketServer {
    pub fn new() -> Self {
        Self { server: NetPeer::new(PeerKind::Server) }
    }

    pub fn init(&mut self) {
        self.server.start(Some(PORT));
    }

    pub fn send_server_discovery_response(&mut self, to: SocketAddr) {
        let data = write_string("My server name");
        self.server.requests.push(NetRequest::SendDiscoveryResponse { to, data });
    }

    /// The library keeps two bytes for the length of a text and the game sends both.
    pub(crate) fn greeting(&self) -> Vec<u8> {
        const BYTES_FOR_THE_LENGTH: usize = 2;
        let greeting = format!("Hello new user: I am your host: {}", self.server.unique_identifier);
        let mut data = write_string(&greeting);
        data.resize(BYTES_FOR_THE_LENGTH + greeting.len(), 0);
        data
    }
}

impl Default for NetworkSocketServer {
    fn default() -> Self {
        Self::new()
    }
}
