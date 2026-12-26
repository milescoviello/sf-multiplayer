use std::net::SocketAddr;

use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet};
use sf_world::Shot;

use crate::lobby::Lobby;

const FULL_EVERY: f64 = 2.0;
const HUNDREDTHS: f32 = 100.0;

#[derive(Default)]
pub struct SnapshotClock {
    tick: u32,
    next: f64,
    next_full: f64,
    world_time: Option<f64>,
}

impl SnapshotClock {
    pub fn restart(&mut self, now: f64) {
        self.next_full = now + 1.0;
        self.world_time = Some(now);
    }
}

pub fn reported_position(update: &[u8]) -> Option<[f32; 2]> {
    let mut reader = Reader::new(update);
    let (y, z) = (reader.i16()?, reader.i16()?);
    Some([f32::from(y) / HUNDREDTHS, f32::from(z) / HUNDREDTHS])
}

pub struct Fight {
    pub shots: Vec<Shot>,
    pub weapon_after: Option<u8>,
}

pub fn reported_fight(update: &[u8]) -> Option<Fight> {
    const SHOOTING: u8 = 1;
    const BEFORE_FIGHT: usize = 8;
    let mut reader = Reader::new(update.get(BEFORE_FIGHT..)?);
    let (state, count) = (reader.u8()?, reader.u16()?);
    let mut shots = Vec::new();
    for _ in 0..count {
        let from = [reader.i16()?, reader.i16()?].map(|value| f32::from(value) / HUNDREDTHS);
        let toward = [reader.i8()?, reader.i8()?].map(|value| f32::from(value) / HUNDREDTHS);
        shots.push(Shot { from, toward, object: reader.u16()? });
    }
    let weapon_after = reader.u8()?.checked_sub(1);
    if state != SHOOTING {
        shots.clear();
    }
    Some(Fight { shots, weapon_after })
}

impl Lobby {
    pub(crate) fn tick_world(&mut self) {
        if !self.round.match_on {
            return;
        }
        let last = self.snapshots.world_time.replace(self.now).unwrap_or(self.now);
        self.world.advance(self.now - last);
        for event in self.world.take_events() {
            self.broadcast(Packet::new(event.kind, &event.body).on(event.channel));
        }
        if self.now < self.snapshots.next {
            return;
        }
        let interval = 1.0 / self.settings.snapshots_per_second;
        self.snapshots.next = (self.snapshots.next + interval).max(self.now);
        self.snapshots.tick += 1;
        let full = self.now >= self.snapshots.next_full;
        if full {
            self.snapshots.next_full = self.now + FULL_EVERY;
        }
        let body = self.snapshot_body(full);
        self.broadcast_to_plugins(Packet::new(MsgType::WORLD_STATE_SNAPSHOT, &body));
    }

    pub(crate) fn send_keyframe(&mut self, to: SocketAddr) {
        if self.round.match_on {
            let body = self.snapshot_body(true);
            self.send(to, Packet::new(MsgType::WORLD_STATE_SNAPSHOT, &body));
        }
    }

    fn snapshot_body(&mut self, full: bool) -> Vec<u8> {
        let objects = self.world.objects(full);
        let platforms = self.world.platforms();
        let players: Vec<_> = self
            .clients
            .players()
            .filter_map(|(slot, client)| Some((slot, client.reported?, client.last_input)))
            .collect();
        let mut out = Writer::with_capacity(16 + players.len() * 17 + objects.len() * 28 + platforms.len() * 33);
        out.u32(self.snapshots.tick).u8(players.len() as u8);
        for (slot, place, last_input) in players {
            out.u8(slot).f32(0.0).f32(place.y).f32(place.z).u32(last_input);
        }
        out.u16(objects.len() as u16);
        for object in &objects {
            out.u16(object.index).f32(0.0).f32(object.y).f32(object.z).f32(object.euler_z());
        }
        let no_projectiles = 0;
        out.u16(no_projectiles).u16(platforms.len() as u16);
        for platform in &platforms {
            out.f32(platform.key[0]).f32(platform.key[1]);
            out.f32(platform.position[0]).f32(platform.position[1]).f32(platform.position[2]);
        }
        out.u16(platforms.len() as u16);
        for platform in &platforms {
            out.f32(platform.key[0]).f32(platform.key[1]).u8(platform.state.len() as u8).bytes(&platform.state);
        }
        out.u16(objects.len() as u16);
        for object in &objects {
            out.u16(object.index).f32(object.up_y).f32(object.up_z);
        }
        out.finish()
    }
}
