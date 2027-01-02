use std::net::SocketAddr;

use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet, channel};

use crate::clients::{Client, Player};
use crate::comp::color;
use crate::lobby::Lobby;
use crate::maps::MapWrapper;

const SLOTS: u8 = 4;
const LOBBY: u32 = 0;
const PLAYER_STATS: usize = 13;
const SPAWNS_DEAD: u8 = 1;
const SPAWNS_ALIVE: u8 = 0;
const WATCH_ONLY: u8 = 1;
const NO_SEAT_TO_WATCH: &str = "This lobby has no free seat for spectators.";

struct Seats {
    slots: Vec<u8>,
    spectator: bool,
}

impl Seats {
    fn of(client: &Client) -> Option<Self> {
        let slots: Vec<u8> = client.players.iter().map(|player| player.slot).collect();
        (!slots.is_empty()).then_some(Self { slots, spectator: client.spectator })
    }
}

impl Lobby {
    pub(crate) fn requesting_index(&mut self, from: SocketAddr, body: &[u8]) {
        let mut request = Reader::new(body);
        let Some(steam_id) = request.u64() else { return };
        let players_at_that_pc = request.u8().unwrap_or(1).clamp(1, SLOTS);
        let watch_only = request.u8() == Some(WATCH_ONLY);
        let held = self.seats_held(from, steam_id);
        if held.is_none() && self.clients.connected_players() + usize::from(players_at_that_pc) > usize::from(SLOTS) {
            return self.refuse(from, steam_id);
        }
        let seats = if self.playback.is_on() {
            self.seat_viewer(from, steam_id).map(|slot| Seats { slots: vec![slot], spectator: true })
        } else {
            self.seats_for(held, players_at_that_pc, watch_only)
        };
        let Some(seats) = seats else {
            if watch_only {
                self.send(from, Packet::new(MsgType::ANNOUNCE, NO_SEAT_TO_WATCH.as_bytes()));
            } else if players_at_that_pc > 1 {
                return self.refuse(from, steam_id);
            }
            self.clients.remove(from);
            return;
        };
        self.add_client_to_list(from, steam_id, &seats);
        if let Some(last) = seats.slots.last() {
            self.welcome_in(from, *last, steam_id);
        }
    }

    fn refuse(&mut self, from: SocketAddr, steam_id: u64) {
        self.send(from, Packet::new(MsgType::CLIENT_INIT, &[0]).from_user(steam_id));
        self.clients.remove(from);
    }

    fn seats_held(&mut self, from: SocketAddr, steam_id: u64) -> Option<Seats> {
        let earlier = self.clients.take_where(|client| {
            client.address != from && steam_id != 0 && client.steam_id == steam_id && !client.players.is_empty()
        });
        for player in earlier.iter().flat_map(Client::playing) {
            self.world.remove_player(player.slot);
        }
        earlier.last().or_else(|| self.clients.at(from)).and_then(Seats::of)
    }

    fn seats_for(&self, held: Option<Seats>, players_at_that_pc: u8, watch_only: bool) -> Option<Seats> {
        let players = self.settings.players;
        let held = held.filter(|held| held.spectator || !watch_only);
        if players_at_that_pc == 1 || watch_only {
            let first = if watch_only { players } else { 0 };
            let slot = held.as_ref().and_then(|held| held.slots.first().copied());
            let slot = slot.or_else(|| self.clients.free_slot(first..self.settings.seats()))?;
            let spectator = held.map_or(slot >= players, |held| held.spectator);
            return Some(Seats { slots: vec![slot], spectator });
        }
        let mut slots = held.filter(|held| !held.spectator).map_or_else(Vec::new, |held| held.slots);
        slots.truncate(usize::from(players_at_that_pc));
        while slots.len() < usize::from(players_at_that_pc) {
            slots.push((0..players).find(|slot| self.clients.is_free(*slot) && !slots.contains(slot))?);
        }
        Some(Seats { slots, spectator: false })
    }

    fn add_client_to_list(&mut self, from: SocketAddr, steam_id: u64, seats: &Seats) {
        let now = self.now;
        let Some(client) = self.clients.at_mut(from) else { return };
        client.steam_id = steam_id;
        client.spectator = seats.spectator;
        client.joined_at = Some(now);
        let before = std::mem::take(&mut client.players);
        let known = |slot: &u8| before.iter().find(|player| player.slot == *slot).copied();
        client.players = seats.slots.iter().map(|slot| known(slot).unwrap_or_else(|| Player::new(*slot))).collect();
        for slot in seats.slots.iter().filter(|slot| known(slot).is_none()) {
            let role = if seats.spectator { "spectator" } else { "player" };
            self.log.push(format!("{} joined as a {role}, Steam ID {steam_id}, from {from}", color(*slot)));
        }
        for gone in before.iter().filter(|player| !seats.slots.contains(&player.slot)) {
            self.world.remove_player(gone.slot);
            self.tell_player_left(gone.slot, steam_id);
        }
        if seats.spectator {
            return;
        }
        for (place, slot) in seats.slots.iter().enumerate().filter(|(_, slot)| known(slot).is_none()) {
            let mut joined = Writer::default();
            joined.u8(*slot).u64(steam_id);
            let joined = joined.finish();
            let joined = Packet::new(MsgType::CLIENT_JOINED, &joined).from_user(steam_id);
            if place == 0 { self.broadcast_except(from, joined) } else { self.broadcast(joined) }
        }
    }

    fn welcome_in(&mut self, to: SocketAddr, slot: u8, steam_id: u64) {
        let options = self.playback.options(to).unwrap_or_else(|| self.settings.game_options());
        let init = self.init_body(to, slot, steam_id, options);
        self.send(to, Packet::new(MsgType::CLIENT_INIT, &init).from_user(steam_id));
        if !self.playback.is_on() {
            self.issue_token(to);
        }
        let items = self.rotation.workshop_items(&self.files.pack);
        let mut maps = Writer::default();
        maps.u16(items.len() as u16);
        for item in items {
            maps.u64(item);
        }
        let maps = maps.finish();
        let maps = Packet::new(MsgType::WORKSHOP_MAPS_LOADED, &maps).from_user(steam_id);
        self.send(to, maps.on(channel::EVENTS));
        self.send(to, Packet::new(MsgType::OPTIONS_CHANGED, &options).from_user(steam_id));
        if self.scene_for_a_newcomer() != LOBBY {
            for gun in self.world.spawned_weapons_without_an_id() {
                self.send(to, Packet::new(MsgType::WEAPON_SPAWNED, &gun));
            }
        }
    }

    fn init_body(&self, to: SocketAddr, slot: u8, steam_id: u64, options: [u8; 4]) -> Vec<u8> {
        let seats = if self.playback.is_on() { SLOTS } else { self.settings.seats() };
        let MapWrapper { map_type, map_data } = MapWrapper::of(self.scene_for_a_newcomer(), &self.files.pack);
        let mut out = Writer::default();
        out.u8(1).u8(slot).u8(seats).u8(map_type).u32(map_data.len() as u32).bytes(&map_data);
        let own = self.clients.at(to);
        for seat in 0..SLOTS {
            if own.is_some_and(|client| client.has_seat(seat)) {
                out.u64(steam_id);
                continue;
            }
            let recorded = self.playback.player_in(to, seat);
            let other = recorded.or_else(|| self.clients.in_slot(seat).map(|client| client.steam_id));
            out.u64(other.unwrap_or(0));
            if other.is_some_and(|id| id != 0) {
                out.bytes(&[0; PLAYER_STATS * 4]).u32(0);
            }
        }
        if self.scene_for_a_newcomer() == LOBBY {
            out.u16(0);
        } else {
            out.bytes(&self.world.spawned_weapons());
        }
        out.bytes(&options);
        out.finish()
    }

    /// Given the running map, the game loads it and the newcomer watches or joins there instead of waiting in the lobby.
    /// COMP restarts the map for a newcomer, so it sends that one map change.
    fn scene_for_a_newcomer(&self) -> u32 {
        if self.round.match_on && self.settings.comp.is_none() { self.round.scene } else { LOBBY }
    }

    pub(crate) fn requesting_to_spawn(&mut self, from: SocketAddr, body: &[u8]) {
        let (Some(asks_for), Some(place)) = (body.first().copied(), body.get(1..25)) else { return };
        let Some(client) = self.clients.at(from) else { return };
        let is_asked_for = |player: &&Player| player.slot == asks_for || client.players.len() == 1;
        let Some(Player { slot, spawned: was_spawned, .. }) = client.players.iter().find(is_asked_for).copied() else {
            return;
        };
        let (steam_id, spectator) = (client.steam_id, client.spectator);
        if self.playback.is_on() {
            return self.begin_playback(from);
        }
        if spectator {
            if !was_spawned {
                let text = format!("You're spectating this lobby (players: {}).", self.settings.players);
                self.tell(from, &text);
            }
            self.mark_spawned(from, slot, false);
            return;
        }
        let players_besides_the_host = self.clients.players().count() - 1;
        let waits_for_next_round = self.round.match_on && self.round.fighting && players_besides_the_host > 1;
        self.mark_spawned(from, slot, waits_for_next_round);

        let mut spawned = Writer::default();
        spawned.u8(slot).bytes(place).u8(if waits_for_next_round { SPAWNS_DEAD } else { SPAWNS_ALIVE }).u32(0);
        self.broadcast(Packet::new(MsgType::CLIENT_SPAWNED, &spawned.finish()).from_user(steam_id));

        self.restart_for_late_player();
        self.greet(from);
    }

    fn mark_spawned(&mut self, address: SocketAddr, slot: u8, dead: bool) {
        if let Some(player) = self.clients.at_mut(address).and_then(|client| client.player_mut(slot)) {
            player.spawned = true;
            player.dead = dead.then_some(f64::NEG_INFINITY).or(player.dead);
        }
    }

    fn greet(&mut self, address: SocketAddr) {
        let Some(client) = self.clients.at_mut(address) else { return };
        if !std::mem::replace(&mut client.welcomed, true) {
            let text = format!("Welcome to lobby {}. Type /help for commands.", self.settings.code);
            self.tell(address, &text);
        }
    }

    /// Once per player and map, when its map has loaded: a client restarts its animations each time it gets this.
    pub(crate) fn send_map_state(&mut self, to: SocketAddr) {
        if !self.round.match_on {
            return;
        }
        if let Some(weapons) = self.world.ground_weapons() {
            self.send(to, Packet::new(MsgType::GROUND_WEAPONS_INIT, &weapons));
        }
        for info in self.world.map_infos() {
            self.send(to, Packet::new(MsgType::MAP_INFO, &info));
        }
    }

    pub(crate) fn tell_player_left(&mut self, slot: u8, steam_id: u64) {
        let mut body = Writer::default();
        body.u8(slot).u64(steam_id);
        self.broadcast_to_plugins(Packet::new(MsgType::PLAYER_LEFT, &body.finish()));
    }
}
