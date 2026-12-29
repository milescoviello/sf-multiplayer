use std::net::SocketAddr;
use std::ops::Range;

use sf_protocol::channel;

use crate::equalizer::Held;

pub const MOST_CLIENTS: usize = 64;

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub value: u32,
    pub confirmed: bool,
    pub sent_at: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Reported {
    pub at: f64,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug)]
pub struct Client {
    pub address: SocketAddr,
    pub steam_id: u64,
    pub slot: Option<u8>,
    pub spectator: bool,
    pub last_seen: f64,
    pub joined_at: Option<f64>,
    pub spawned: bool,
    pub welcomed: bool,
    pub ready: bool,
    pub map_scene: u32,
    pub map_round_id: Option<u32>,
    pub dead: Option<f64>,
    pub admin: bool,
    pub round_trip_ms: Option<f32>,
    pub last_input: u32,
    pub reported: Option<Reported>,
    pub weapon: Option<u8>,
    pub token: Option<Token>,
    pub plugin: Option<SocketAddr>,
    pub plugin_proven: bool,
    pub version: Option<String>,
    pub version_checked: bool,
    pub kick_at: Option<f64>,
    pub pickups_since_release: u32,
    pub released_at: Option<f64>,
    pub push_tokens: f64,
    pub push_tokens_at: f64,
    pub held: Held,
}

impl Client {
    pub fn new(address: SocketAddr, now: f64) -> Self {
        Self {
            address,
            steam_id: 0,
            slot: None,
            spectator: false,
            last_seen: now,
            joined_at: None,
            spawned: false,
            welcomed: false,
            ready: false,
            map_scene: u32::MAX,
            map_round_id: None,
            dead: None,
            admin: false,
            round_trip_ms: None,
            last_input: 0,
            reported: None,
            weapon: None,
            token: None,
            plugin: None,
            plugin_proven: false,
            version: None,
            version_checked: false,
            kick_at: None,
            pickups_since_release: 0,
            released_at: None,
            push_tokens: 0.0,
            push_tokens_at: f64::NEG_INFINITY,
            held: Held::default(),
        }
    }

    pub fn joined(&self) -> bool {
        self.joined_at.is_some()
    }

    pub fn player_slot(&self) -> Option<u8> {
        self.slot.filter(|_| self.joined() && !self.spectator)
    }

    pub fn event_channel(&self) -> u8 {
        self.slot.map_or(channel::DEFAULT, channel::player_event)
    }

    pub fn one_way_seconds(&self) -> f64 {
        self.round_trip_ms.map_or(0.0, |ms| f64::from(ms) / 2000.0)
    }
}

#[derive(Default)]
pub struct Clients {
    list: Vec<Client>,
}

impl Clients {
    pub fn iter(&self) -> impl Iterator<Item = &Client> {
        self.list.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Client> {
        self.list.iter_mut()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.list.len() >= MOST_CLIENTS
    }

    pub fn joined(&self) -> impl Iterator<Item = &Client> {
        self.list.iter().filter(|client| client.joined())
    }

    pub fn players(&self) -> impl Iterator<Item = (u8, &Client)> {
        self.list.iter().filter_map(|client| Some((client.player_slot()?, client)))
    }

    pub fn player_slots(&self) -> Vec<u8> {
        let mut slots: Vec<u8> = self.players().map(|(slot, _)| slot).collect();
        slots.sort_unstable();
        slots
    }

    pub fn at(&self, address: SocketAddr) -> Option<&Client> {
        self.list.iter().find(|client| client.address == address)
    }

    pub fn at_mut(&mut self, address: SocketAddr) -> Option<&mut Client> {
        self.list.iter_mut().find(|client| client.address == address)
    }

    pub fn in_slot(&self, slot: u8) -> Option<&Client> {
        self.list.iter().find(|client| client.joined() && client.slot == Some(slot))
    }

    pub fn in_slot_mut(&mut self, slot: u8) -> Option<&mut Client> {
        self.list.iter_mut().find(|client| client.joined() && client.slot == Some(slot))
    }

    pub fn with_token(&mut self, steam_id: u64, token: u32) -> Option<&mut Client> {
        self.list.iter_mut().find(|client| {
            client.joined() && client.steam_id == steam_id && client.token.is_some_and(|held| held.value == token)
        })
    }

    pub fn add(&mut self, client: Client) {
        self.remove(client.address);
        self.list.push(client);
    }

    pub fn remove(&mut self, address: SocketAddr) -> Option<Client> {
        let index = self.list.iter().position(|client| client.address == address)?;
        Some(self.list.remove(index))
    }

    pub fn take_where(&mut self, matches: impl Fn(&Client) -> bool) -> Vec<Client> {
        self.list.extract_if(.., |client| matches(client)).collect()
    }

    pub fn free_slot(&self, mut seats: Range<u8>) -> Option<u8> {
        seats.find(|slot| self.list.iter().all(|client| client.slot != Some(*slot)))
    }
}
