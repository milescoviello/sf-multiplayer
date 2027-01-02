use std::net::SocketAddr;

use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet, channel};

use crate::comp::color;
use crate::lobby::Lobby;
use crate::maps::MapWrapper;

pub const NOBODY: u8 = 255;
const LONGEST_LOAD: f64 = 5.0;
const LONGEST_COMP_LOAD: f64 = 12.0;
const FIRST_MAP_DELAY: f64 = 5.0;

#[derive(Default)]
pub struct Round {
    pub match_on: bool,
    pub fighting: bool,
    pub start_window: Option<(f64, f64)>,
    pub advance_at: Option<f64>,
    pub scene: u32,
    pub map_round_id: u32,
    pub winner: Option<u8>,
    pub fought_by: Vec<u8>,
    pub placed: Vec<u8>,
    pub void: bool,
    pub same_map: bool,
}

struct Standing {
    players: usize,
    alive: Vec<u8>,
}

impl Lobby {
    fn standing(&self) -> Standing {
        let alive = self.clients.players().filter(|player| player.dead.is_none()).map(|player| player.slot).collect();
        Standing { players: self.clients.players().count(), alive }
    }

    pub(crate) fn full(&self) -> bool {
        self.clients.players().count() >= self.settings.players as usize
    }

    pub(crate) fn tick_round(&mut self) {
        if self.round.advance_at.is_some_and(|at| self.now >= at) {
            self.round.advance_at = None;
            self.next_round();
        }
        self.start_when_ready();
    }

    fn open_start_window(&mut self, earliest: f64) {
        let longest = if self.settings.comp.is_some() { LONGEST_COMP_LOAD } else { LONGEST_LOAD };
        self.round.fighting = false;
        self.round.start_window = Some((self.now + earliest, self.now + earliest + longest));
        for client in self.clients.iter_mut() {
            client.ready = false;
            client.map_scene = u32::MAX;
            client.map_round_id = None;
            client.players.iter_mut().for_each(|player| player.spawned = false);
        }
    }

    fn start_when_ready(&mut self) {
        let Some((earliest, latest)) = self.round.start_window else { return };
        if self.now < earliest || (self.settings.comp.is_some() && !self.full()) {
            return;
        }
        let unready = self.clients.playing().filter(|client| !client.ready).count();
        if (unready > 0 || self.clients.players().next().is_none()) && self.now < latest {
            return;
        }
        self.round.start_window = None;
        if self.settings.comp.is_some() && self.round.match_on && self.round.advance_at.is_none() && self.has_unplaced()
        {
            self.void_round("Both players are here: restarting the round.", 0.0);
            return;
        }
        self.start_fight();
    }

    fn start_fight(&mut self) {
        self.broadcast(Packet::new(MsgType::START_MATCH, &[]));
        self.round.fighting = true;
        self.round.fought_by = self.clients.player_slots();
        self.world.start_fight();
        let extra = self.world.extra_weapon_delay();
        let first = self.settings.weapon_drops.first_delay(&mut self.random);
        let countdown = 1.0;
        self.drops.next = Some(self.now + countdown + first + extra);
        self.restart_for_late_player();
    }

    pub(crate) fn ready_up(&mut self, from: SocketAddr, body: &[u8]) {
        if self.playback.is_on() {
            return self.playback.viewer_ready(from);
        }
        let reported = (|| {
            let mut data = Reader::new(body);
            let named = data.u8()?;
            data.bytes(usize::from(named))?;
            let scene = data.u32()?;
            let round_id = data.u32();
            Some((scene, round_id))
        })();
        let map = MapWrapper::of(self.round.scene, &self.files.pack);
        let current = map.first_number();
        let current_round = self.round.map_round_id;
        let reported_round = reported.and_then(|(_, round_id)| round_id);
        let current_ready = reported.is_none_or(|(scene, round_id)| {
            scene == current && round_id.is_none_or(|round_id| round_id == current_round)
        });
        let (needs_map, first) = {
            let Some(client) = self.clients.at_mut(from) else { return };
            let first = !client.ready && current_ready;
            let acknowledged =
                client.map_scene == current && (reported_round.is_none() || client.map_round_id == Some(current_round));
            if current_ready {
                client.ready = true;
                client.map_scene = current;
                if reported_round.is_some() {
                    client.map_round_id = Some(current_round);
                }
            }
            let needs_map = reported.is_some_and(|(scene, round_id)| {
                (scene != current || round_id.is_some_and(|round_id| round_id != current_round)) && !acknowledged
            });
            (needs_map, first)
        };
        let needs_start = current_ready && (first || needs_map);
        if needs_map {
            self.send(from, Packet::new(MsgType::MAP_CHANGE, &self.map_change(map)));
        }
        if needs_start {
            self.send_map_state(from);
        }
        if current_ready && self.round.match_on && self.round.fighting {
            self.send(from, Packet::new(MsgType::START_MATCH, &[]));
        }
    }

    pub(crate) fn reported_death(&mut self, from: SocketAddr, on_channel: u8) {
        let waiting = self.round.match_on && !self.round.fighting;
        let now = self.now;
        let Some(client) = self.clients.at_mut(from) else { return };
        let at = now - client.one_way_seconds();
        let Some(slot) = channel::slot_of(on_channel).filter(|_| client.is_playing()) else { return };
        let Some(player) = client.player_mut(slot).filter(|player| !waiting && player.dead.is_none()) else { return };
        player.dead = Some(at);
        self.world.kill_player(slot);
        if self.round.match_on {
            self.end_round_if_decided();
        } else {
            let standing = self.standing();
            if standing.players >= 2 && standing.alive.len() <= 1 {
                self.start_match();
            }
        }
    }

    pub(crate) fn end_round_if_decided(&mut self) {
        if !self.round.match_on || !self.round.fighting || self.round.advance_at.is_some() {
            return;
        }
        let standing = self.standing();
        let contested = self.round.fought_by.len().max(standing.players) >= 2;
        let decided = if contested { standing.alive.len() <= 1 } else { standing.alive.is_empty() };
        if decided {
            self.round.advance_at = Some(self.now + self.settings.round_end_delay);
        }
    }

    pub(crate) fn player_left_round(&mut self) {
        if !self.round.match_on {
            return;
        }
        if self.settings.comp.is_none() {
            self.end_round_if_decided();
        } else if self.round.fighting && self.round.advance_at.is_none() {
            let text = "A player left: this round doesn't count and will be replayed on the same map.";
            self.void_round(text, self.settings.round_end_delay);
        }
    }

    fn has_unplaced(&self) -> bool {
        self.clients.players().any(|player| !self.round.placed.contains(&player.slot))
    }

    pub(crate) fn restart_for_late_player(&mut self) {
        let in_fight = self.round.match_on && self.round.fighting && self.round.advance_at.is_none();
        if self.settings.comp.is_none() || !in_fight || self.clients.players().count() < 2 {
            return;
        }
        let late =
            self.has_unplaced() || self.clients.players().any(|player| !self.round.fought_by.contains(&player.slot));
        if late {
            self.void_round("Both players are here: restarting the round.", self.settings.round_end_delay);
        }
    }

    fn void_round(&mut self, why: &str, delay: f64) {
        self.round.void = true;
        self.round.same_map = true;
        self.announce(why);
        self.round.advance_at = Some(self.now + delay);
    }

    fn winner(&self) -> u8 {
        let standing = self.standing();
        if self.round.void || self.round.fought_by.len().max(standing.players) < 2 {
            return NOBODY;
        }
        match standing.alive[..] {
            [survivor] => survivor,
            [] => {
                let deaths = self.clients.players().filter_map(|player| Some((player.slot, player.dead?)));
                deaths.max_by(|a, b| a.1.total_cmp(&b.1)).map_or(NOBODY, |(slot, _)| slot)
            }
            _ => NOBODY,
        }
    }

    fn next_round(&mut self) {
        let winner = self.winner();
        self.record_point(winner);
        self.split_recording();
        let same_map = std::mem::take(&mut self.round.same_map);
        self.round.void = false;
        self.kills.next_round();
        if !same_map {
            self.round.scene = self.rotation.next(&mut self.random);
        }
        self.change_map(winner, self.settings.next_match_delay);
    }

    pub(crate) fn switch_map(&mut self, scene: u32) {
        self.round.scene = scene;
        self.round.advance_at = None;
        self.change_map(NOBODY, self.settings.next_match_delay);
    }

    pub(crate) fn start_match(&mut self) {
        if self.round.match_on || self.playback.is_on() {
            return;
        }
        self.round.scene = self.rotation.next(&mut self.random);
        self.round.match_on = true;
        self.start_recording();
        self.change_map(NOBODY, FIRST_MAP_DELAY.max(self.settings.next_match_delay + 2.0));
    }

    fn change_map(&mut self, winner: u8, start_after: f64) {
        self.round.map_round_id = self.round.map_round_id.wrapping_add(1);
        self.round.winner = (winner != NOBODY).then_some(winner);
        for player in self.clients.iter_mut().flat_map(|client| &mut client.players) {
            (player.dead, player.pickups_since_release, player.released_at) = (None, 0, None);
        }
        self.log_map_change(winner);
        self.send_spawns();
        let map = MapWrapper::of(self.round.scene, &self.files.pack);
        self.broadcast(Packet::new(MsgType::MAP_CHANGE, &self.map_change(map)));
        self.world.load(self.round.scene);
        self.drops.next = None;
        self.snapshots.restart(self.now);
        self.open_start_window(start_after);
    }

    fn map_change(&self, MapWrapper { map_type, map_data }: MapWrapper) -> Vec<u8> {
        let mut body = Writer::default();
        body.u8(self.round.winner.unwrap_or(NOBODY)).u8(map_type).bytes(&map_data).u32(self.round.map_round_id);
        body.finish()
    }

    fn log_map_change(&mut self, winner: u8) {
        let map =
            self.files.pack.maps.iter().find(|map| map.scene == self.round.scene).map_or("?", |map| map.name.as_str());
        let result = if winner == NOBODY { String::new() } else { format!("{} won, ", color(winner)) };
        self.log.push(format!("{result}next map {map}"));
    }

    pub(crate) fn reset_match(&mut self) {
        self.recorder.stop();
        let map_round_id = self.round.map_round_id;
        self.round = Round { map_round_id, ..Round::default() };
        self.score = crate::comp::Score::default();
        self.drops.next = None;
        self.world.unload();
    }
}
