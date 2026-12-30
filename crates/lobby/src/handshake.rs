use std::net::SocketAddr;

use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet, channel};

use crate::comp::color;
use crate::lobby::Lobby;

const SLOTS: u8 = 4;
const PLAYER_STATS: usize = 13;
const SPAWNS_DEAD: u8 = 1;
const SPAWNS_ALIVE: u8 = 0;
const WATCH_ONLY: u8 = 1;
const NO_SEAT_TO_WATCH: &str = "This lobby has no free seat for spectators.";

type Seat = (Option<u8>, bool);

impl Lobby {
    pub(crate) fn requesting_index(&mut self, from: SocketAddr, body: &[u8]) {
        let mut request = Reader::new(body);
        let Some(steam_id) = request.u64() else { return };
        let players_at_that_pc = request.u8().unwrap_or(1).clamp(1, SLOTS);
        let watch_only = request.u8() == Some(WATCH_ONLY);
        let earlier = self.clients.take_where(|client| {
            client.address != from && steam_id != 0 && client.steam_id == steam_id && client.slot.is_some()
        });
        let kept_seat = earlier.last().map(|client| (client.slot, client.spectator));
        for client in &earlier {
            if let Some(slot) = client.player_slot() {
                self.world.remove_player(slot);
            }
        }
        let own_seat = self.clients.at(from).filter(|client| client.slot.is_some());
        let own_seat = own_seat.map(|client| (client.slot, client.spectator));
        if kept_seat.is_none() && own_seat.is_none() {
            let connected_players = self.clients.connected_players();
            if connected_players + usize::from(players_at_that_pc) > usize::from(SLOTS) {
                self.send(from, Packet::new(MsgType::CLIENT_INIT, &[0]).from_user(steam_id));
                self.clients.remove(from);
                return;
            }
        }
        let seat = if self.playback.is_on() {
            self.seat_viewer(from, steam_id).map(|slot| (Some(slot), true))
        } else {
            self.seat_for(kept_seat.or(own_seat), watch_only)
        };
        let Some((Some(slot), spectator)) = seat else {
            if watch_only {
                self.send(from, Packet::new(MsgType::ANNOUNCE, NO_SEAT_TO_WATCH.as_bytes()));
            }
            self.clients.remove(from);
            return;
        };
        let now = self.now;
        let Some(client) = self.clients.at_mut(from) else { return };
        client.steam_id = steam_id;
        client.slot = Some(slot);
        client.spectator = spectator;
        client.joined_at = Some(now);
        if own_seat.is_none() {
            let role = if spectator { "spectator" } else { "player" };
            self.log.push(format!("{} joined as a {role}, Steam ID {steam_id}, from {from}", color(slot)));
        }
        self.welcome_in(from, slot, steam_id);
    }

    fn seat_for(&self, held: Option<Seat>, watch_only: bool) -> Option<Seat> {
        let players = self.settings.players;
        let first = if watch_only { players } else { 0 };
        held.filter(|(_, spectator)| *spectator || !watch_only).or_else(|| {
            let slot = self.clients.free_slot(first..self.settings.seats())?;
            Some((Some(slot), slot >= players))
        })
    }

    fn welcome_in(&mut self, to: SocketAddr, slot: u8, steam_id: u64) {
        let options = self.playback.options(to).unwrap_or_else(|| self.settings.game_options());
        let init = self.init_body(to, slot, steam_id, options);
        self.send(to, Packet::new(MsgType::CLIENT_INIT, &init).from_user(steam_id));
        if !self.playback.is_on() {
            self.issue_token(to);
        }
        let no_workshop_maps = [0, 0];
        let maps = Packet::new(MsgType::WORKSHOP_MAPS_LOADED, &no_workshop_maps).from_user(steam_id);
        self.send(to, maps.on(channel::EVENTS));
        self.send(to, Packet::new(MsgType::OPTIONS_CHANGED, &options).from_user(steam_id));
    }

    fn init_body(&self, to: SocketAddr, slot: u8, steam_id: u64, options: [u8; 4]) -> Vec<u8> {
        let seats = if self.playback.is_on() { SLOTS } else { self.settings.seats() };
        let mut out = Writer::default();
        out.u8(1).u8(slot).u8(seats).u8(0).u32(4).u32(self.scene_for_a_newcomer());
        for seat in 0..SLOTS {
            if seat == slot {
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
        out.u16(0).bytes(&options);
        out.finish()
    }

    /// Given the running map, the game loads it and the newcomer watches or joins there instead of waiting in the lobby.
    /// COMP restarts the map for a newcomer, so it sends that one map change.
    fn scene_for_a_newcomer(&self) -> u32 {
        const LOBBY: u32 = 0;
        if self.round.match_on && self.settings.comp.is_none() { self.round.scene } else { LOBBY }
    }

    pub(crate) fn requesting_to_spawn(&mut self, from: SocketAddr, body: &[u8]) {
        let Some(place) = body.get(1..25) else { return };
        let Some(client) = self.clients.at(from) else { return };
        let (Some(slot), steam_id, spectator, was_spawned) =
            (client.slot, client.steam_id, client.spectator, client.spawned)
        else {
            return;
        };
        if self.playback.is_on() {
            return self.begin_playback(from);
        }
        if spectator {
            if !was_spawned {
                let text = format!("You're spectating this lobby (players: {}).", self.settings.players);
                self.tell(from, &text);
            }
            self.mark_spawned(from, false);
            return;
        }
        let others = self.clients.player_slots().into_iter().filter(|other| *other != slot).count();
        let waits_for_next_round = self.round.match_on && self.round.fighting && others > 1;
        self.mark_spawned(from, waits_for_next_round);

        let mut joined = Writer::default();
        joined.u8(slot).u64(steam_id);
        self.broadcast_except(from, Packet::new(MsgType::CLIENT_JOINED, &joined.finish()).from_user(steam_id));
        let mut spawned = Writer::default();
        spawned.u8(slot).bytes(place).u8(if waits_for_next_round { SPAWNS_DEAD } else { SPAWNS_ALIVE }).u32(0);
        self.broadcast(Packet::new(MsgType::CLIENT_SPAWNED, &spawned.finish()).from_user(steam_id));

        self.restart_for_late_player();
        self.greet(from);
    }

    fn mark_spawned(&mut self, address: SocketAddr, dead: bool) {
        if let Some(client) = self.clients.at_mut(address) {
            client.spawned = true;
            client.dead = dead.then_some(f64::NEG_INFINITY).or(client.dead);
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
