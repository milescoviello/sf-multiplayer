use std::net::SocketAddr;

use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet};

use crate::lobby::Lobby;

const MARK: [u8; 2] = *b"SF";
const LONGEST_ROUND_TRIP_MS: f64 = 5000.0;

#[derive(Default)]
pub struct PingClock {
    next: f64,
    rounds: u32,
}

impl Lobby {
    pub(crate) fn tick_pings(&mut self) {
        if self.now < self.pings.next {
            return;
        }
        self.pings.next = self.now + 1.0;
        let mut body = Writer::default();
        body.bytes(&MARK).u32((self.now * 1000.0) as u32);
        let body = body.finish();
        let targets: Vec<_> = self.clients.joined().map(|client| (client.address, client.steam_id)).collect();
        for (address, steam_id) in targets {
            self.send(address, Packet::new(MsgType::PING, &body).from_user(steam_id));
        }
        if self.pings.rounds.is_multiple_of(2) {
            self.share_pings();
        }
        self.pings.rounds += 1;
    }

    fn share_pings(&mut self) {
        let known: Vec<_> =
            self.clients.in_slots().filter_map(|(slot, client)| Some((slot, client.round_trip_ms?))).collect();
        if known.is_empty() {
            return;
        }
        let mut body = Writer::default();
        body.u8(known.len() as u8);
        for (slot, ms) in known {
            body.u8(slot).u16(ms.round() as u16);
        }
        self.broadcast_to_plugins(Packet::new(MsgType::PLAYER_PINGS, &body.finish()));
    }

    pub(crate) fn ping_response(&mut self, from: SocketAddr, body: &[u8]) {
        let mut reader = Reader::new(body);
        if reader.array() != Some(MARK) {
            return;
        }
        let Some(sent) = reader.u32() else { return };
        let ms = self.now * 1000.0 - f64::from(sent);
        if !(0.0..=LONGEST_ROUND_TRIP_MS).contains(&ms) {
            return;
        }
        if let Some(client) = self.clients.at_mut(from) {
            let ms = ms as f32;
            client.round_trip_ms = Some(client.round_trip_ms.map_or(ms, |smoothed| smoothed * 0.8 + ms * 0.2));
        }
    }

    pub(crate) fn ping_line(&self) -> String {
        let ping = |ms: Option<f32>| ms.map_or("?".to_owned(), |ms| format!("{}ms", ms.round()));
        let pings: Vec<_> = self
            .clients
            .in_slots()
            .map(|(slot, client)| format!("{} {}", crate::comp::color(slot), ping(client.round_trip_ms)))
            .collect();
        format!("Ping: {}", pings.join(", "))
    }
}
