use std::time::Duration;

use sf_protocol::MsgType;

use crate::callback::Thrown;
use crate::net_peer::{NetIncomingMessage, NetPeer, PORT, PeerKind, write_string};

pub struct SocketPlayerLoginInformation {
    player_name: String,
}

impl SocketPlayerLoginInformation {
    pub fn new(player_name: String) -> Self {
        Self { player_name }
    }

    pub fn player_name(&self) -> &str {
        &self.player_name
    }
}

#[derive(Clone, Debug)]
pub struct NetworkSocketClientConnection {
    pub network_client: NetPeer,
}

impl NetworkSocketClientConnection {
    pub fn new() -> Self {
        Self { network_client: NetPeer::new(PeerKind::Client) }
    }

    pub fn init(&mut self, wait: impl FnMut(&mut NetPeer) -> Duration) -> Result<bool, Thrown> {
        const HELLO: u8 = 1;
        let login = SocketPlayerLoginInformation::new("Philip".into());
        self.network_client.start(Some(PORT));
        self.network_client.discover_local_peers();
        let mut hail = vec![HELLO];
        hail.extend(write_string(login.player_name()));
        self.network_client.connect("localhost", PORT, Some(hail));
        self.validate_connection_request(wait)
    }

    fn validate_connection_request(&mut self, mut wait: impl FnMut(&mut NetPeer) -> Duration) -> Result<bool, Thrown> {
        const MOST_WHOLE_SECONDS: u64 = 5;
        while wait(&mut self.network_client).as_secs() <= MOST_WHOLE_SECONDS {
            if let Some(NetIncomingMessage::Data(data)) = self.network_client.inbox.pop_front() {
                let kind = data.first().ok_or(Thrown::EndOfTheMessage)?;
                return Ok(MsgType(*kind) == MsgType::CLIENT_ACCEPTED);
            }
        }
        Ok(false)
    }
}

impl Default for NetworkSocketClientConnection {
    fn default() -> Self {
        Self::new()
    }
}
