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

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub slot: u8,
    pub spawned: bool,
    pub dead: Option<f64>,
    pub last_input: u32,
    pub reported: Option<Reported>,
    pub weapon: Option<u8>,
    pub pickups_since_release: u32,
    pub released_at: Option<f64>,
}

impl Player {
    pub fn new(slot: u8) -> Self {
        Self {
            slot,
            spawned: false,
            dead: None,
            last_input: 0,
            reported: None,
            weapon: None,
            pickups_since_release: 0,
            released_at: None,
        }
    }
}

#[derive(Debug)]
pub struct Client {
    pub address: SocketAddr,
    pub steam_id: u64,
    pub players: Vec<Player>,
    pub spectator: bool,
    pub last_seen: f64,
    pub joined_at: Option<f64>,
    pub welcomed: bool,
    pub ready: bool,
    pub map_scene: u32,
    pub map_round_id: Option<u32>,
    pub admin: bool,
    pub round_trip_ms: Option<f32>,
    pub token: Option<Token>,
    pub plugin: Option<SocketAddr>,
    pub plugin_proven: bool,
    pub version: Option<String>,
    pub version_checked: bool,
    pub kick_at: Option<f64>,
    pub push_tokens: f64,
    pub push_tokens_at: f64,
    pub held: Held,
}

impl Client {
    pub fn new(address: SocketAddr, now: f64) -> Self {
        Self {
            address,
            steam_id: 0,
            players: vec![],
            spectator: false,
            last_seen: now,
            joined_at: None,
            welcomed: false,
            ready: false,
            map_scene: u32::MAX,
            map_round_id: None,
            admin: false,
            round_trip_ms: None,
            token: None,
            plugin: None,
            plugin_proven: false,
            version: None,
            version_checked: false,
            kick_at: None,
            push_tokens: 0.0,
            push_tokens_at: f64::NEG_INFINITY,
            held: Held::default(),
        }
    }

    pub fn joined(&self) -> bool {
        self.joined_at.is_some()
    }

    pub fn first_slot(&self) -> Option<u8> {
        self.players.first().map(|player| player.slot)
    }

    pub fn has_seat(&self, slot: u8) -> bool {
        self.players.iter().any(|player| player.slot == slot)
    }

    pub fn is_playing(&self) -> bool {
        self.joined() && !self.spectator && !self.players.is_empty()
    }

    pub fn playing(&self) -> &[Player] {
        if self.is_playing() { &self.players } else { &[] }
    }

    pub fn player_mut(&mut self, slot: u8) -> Option<&mut Player> {
        self.players.iter_mut().find(|player| player.slot == slot)
    }

    pub fn event_channel(&self) -> u8 {
        self.first_slot().map_or(channel::DEFAULT, channel::player_event)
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

    pub fn connected_players(&self) -> usize {
        self.iter().filter(|client| client.steam_id != 0).map(|client| client.players.len()).sum()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Client> {
        self.list.iter_mut()
    }

    pub fn recipients(&self, ignore_server: bool, ignore_user_id: u64, server_steam_id: u64) -> Vec<SocketAddr> {
        let mut seen = Vec::new();
        self.iter()
            .filter_map(|client| {
                let id = client.steam_id;
                if id == 0
                    || (ignore_server && id == server_steam_id)
                    || (ignore_user_id != 0 && id == ignore_user_id)
                    || seen.contains(&id)
                {
                    return None;
                }
                seen.push(id);
                Some(client.address)
            })
            .collect()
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

    pub fn players(&self) -> impl Iterator<Item = &Player> {
        self.list.iter().flat_map(Client::playing)
    }

    pub fn in_slots(&self) -> impl Iterator<Item = (u8, &Client)> {
        self.playing().flat_map(|client| client.players.iter().map(move |player| (player.slot, client)))
    }

    pub fn playing(&self) -> impl Iterator<Item = &Client> {
        self.list.iter().filter(|client| client.is_playing())
    }

    pub fn player_slots(&self) -> Vec<u8> {
        let mut slots: Vec<u8> = self.players().map(|player| player.slot).collect();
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
        self.list.iter().find(|client| client.joined() && client.has_seat(slot))
    }

    pub fn in_slot_mut(&mut self, slot: u8) -> Option<&mut Client> {
        self.list.iter_mut().find(|client| client.joined() && client.has_seat(slot))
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

    pub fn is_free(&self, slot: u8) -> bool {
        !self.list.iter().any(|client| client.has_seat(slot))
    }

    pub fn free_slot(&self, mut seats: Range<u8>) -> Option<u8> {
        seats.find(|slot| self.is_free(*slot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(address: &str, steam_id: u64) -> Client {
        let mut client = Client::new(address.parse().unwrap(), 0.0);
        client.steam_id = steam_id;
        client.players = vec![Player::new(0)];
        client
    }

    #[test]
    fn client_list_replaces_and_removes_by_address() {
        let mut clients = Clients::default();
        let address = "127.0.0.1:1001".parse().unwrap();
        clients.add(client("127.0.0.1:1001", 10));
        clients.add(client("127.0.0.1:1001", 20));
        assert_eq!(clients.iter().count(), 1);
        assert_eq!(clients.at(address).unwrap().steam_id, 20);
        assert!(clients.remove(address).is_some());
        assert!(clients.remove(address).is_none());
    }

    #[test]
    fn connected_players_ignore_unassigned_ids() {
        let mut clients = Clients::default();
        clients.add(client("127.0.0.1:1001", 0));
        clients.add(client("127.0.0.1:1002", 10));
        clients.add(client("127.0.0.1:1003", 20));
        assert_eq!(clients.connected_players(), 2);
        clients.iter_mut().last().unwrap().players.push(Player::new(1));
        assert_eq!(clients.connected_players(), 3);
    }

    #[test]
    fn recipients_filter_and_deduplicate_like_the_game() {
        let mut clients = Clients::default();
        clients.add(client("127.0.0.1:1001", 0));
        clients.add(client("127.0.0.1:1002", 10));
        clients.add(client("127.0.0.1:1003", 20));
        clients.add(client("127.0.0.1:1004", 10));
        clients.add(client("127.0.0.1:1005", 30));
        assert_eq!(
            clients.recipients(false, 0, 0),
            vec![
                "127.0.0.1:1002".parse().unwrap(),
                "127.0.0.1:1003".parse().unwrap(),
                "127.0.0.1:1005".parse().unwrap()
            ]
        );
        assert_eq!(clients.recipients(true, 20, 10), vec!["127.0.0.1:1005".parse().unwrap()]);
    }
}
