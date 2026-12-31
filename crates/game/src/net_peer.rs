use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;

use sf_protocol::SteamId;

use crate::callback::Thrown;

pub const APP_NAME: &str = "StickFight 1.0";
pub const PORT: u16 = 1337;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PeerKind {
    #[default]
    Client,
    Server,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetRequest {
    Start { kind: PeerKind, port: Option<u16>, hears_of_approvals: bool },
    DiscoverLocalPeers { port: u16 },
    Connect { host: String, port: u16, hail: Option<Vec<u8>> },
    SendDiscoveryResponse { to: SocketAddr, data: Vec<u8> },
    SendMessage { to: SteamId, data: Vec<u8>, channel: u8 },
    Disconnect { connection: SteamId, bye: &'static str },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetIncomingMessage {
    Data(Vec<u8>),
    StatusChanged { connection: SteamId, is_connected: bool },
    DiscoveryRequest { sender: SocketAddr },
    DiscoveryResponse { sender: SocketAddr },
    ForTheLog,
}

#[derive(Clone, Debug, Default)]
pub struct NetPeer {
    pub kind: PeerKind,
    pub requests: Vec<NetRequest>,
    pub inbox: VecDeque<NetIncomingMessage>,
    pub current_mtus: BTreeMap<SteamId, i32>,
    pub unique_identifier: i64,
    pub is_running: bool,
}

impl NetPeer {
    pub fn new(kind: PeerKind) -> Self {
        Self { kind, ..Self::default() }
    }

    pub fn start(&mut self, port: Option<u16>) {
        let hears_of_approvals = self.kind == PeerKind::Server;
        self.is_running = true;
        self.requests.push(NetRequest::Start { kind: self.kind, port, hears_of_approvals });
    }

    pub fn discover_local_peers(&mut self) {
        self.requests.push(NetRequest::DiscoverLocalPeers { port: PORT });
    }

    pub fn connect(&mut self, host: &str, port: u16, hail: Option<Vec<u8>>) {
        self.requests.push(NetRequest::Connect { host: host.into(), port, hail });
    }

    pub fn send_message(&mut self, to: SteamId, data: Vec<u8>, channel: u8) -> Result<(), Thrown> {
        if to == SteamId::UNASSIGNED {
            return Err(Thrown::MissingArgument);
        }
        self.requests.push(NetRequest::SendMessage { to, data, channel });
        Ok(())
    }
}

pub fn write_string(text: &str) -> Vec<u8> {
    const BITS_PER_BYTE: u32 = 7;
    const GOES_ON: usize = 0x80;
    let mut data = Vec::with_capacity(text.len() + 2);
    let mut length = text.len();
    while length >= GOES_ON {
        data.push((length | GOES_ON) as u8);
        length >>= BITS_PER_BYTE;
    }
    data.push(length as u8);
    data.extend(text.as_bytes());
    data
}
