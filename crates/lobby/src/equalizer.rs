use std::collections::VecDeque;
use std::net::SocketAddr;

use sf_protocol::MsgType;

use crate::clients::Client;
use crate::lobby::Lobby;

#[derive(Debug, Default)]
pub struct Held {
    packets: VecDeque<(f64, Vec<u8>)>,
    pickups: VecDeque<(f64, Vec<u8>)>,
}

/// Between players the relay is already even: each sees the other after both delays. Ping only helps with what the
/// server decides (round start, drops, contested pickups), so those reach the faster player as if both had the
/// slower ping.
fn is_evened(kind: MsgType) -> bool {
    matches!(kind, MsgType::WEAPON_SPAWNED | MsgType::WEAPON_WAS_PICKED_UP | MsgType::START_MATCH)
}

impl Lobby {
    fn head_start(&self, client: &Client) -> f64 {
        let Some(comp) = self.settings.comp.as_ref().filter(|comp| comp.equalize_ping) else { return 0.0 };
        let Some(own) = client.round_trip_ms.filter(|_| client.is_playing()) else { return 0.0 };
        let slowest = self.clients.playing().filter_map(|player| player.round_trip_ms).fold(own, f32::max);
        (f64::from(slowest - own) / 2000.0).min(comp.equalize_at_most_ms / 1000.0)
    }

    /// Whatever follows a held packet waits behind it: a pickup must not overtake its weapon's spawn.
    pub(crate) fn hold_if_early(&mut self, to: SocketAddr, kind: MsgType, bytes: Vec<u8>) -> Option<Vec<u8>> {
        let Some(client) = self.clients.at(to) else { return Some(bytes) };
        let wait = if is_evened(kind) { self.head_start(client) } else { 0.0 };
        if wait <= 0.0 && client.held.packets.is_empty() {
            return Some(bytes);
        }
        let due = self.now + wait;
        let client = self.clients.at_mut(to)?;
        let due = client.held.packets.back().map_or(due, |(last, _)| last.max(due));
        client.held.packets.push_back((due, bytes));
        None
    }

    pub(crate) fn hold_pickup(&mut self, from: SocketAddr, body: &[u8]) -> bool {
        let Some(wait) = self.clients.at(from).map(|client| self.head_start(client)).filter(|wait| *wait > 0.0) else {
            return false;
        };
        let due = self.now + wait;
        if let Some(client) = self.clients.at_mut(from) {
            client.held.pickups.push_back((due, body.to_vec()));
        }
        true
    }

    pub(crate) fn tick_equalizer(&mut self) {
        let now = self.now;
        let (mut packets, mut pickups) = (Vec::new(), Vec::new());
        for client in self.clients.iter_mut() {
            while let Some((_, bytes)) = client.held.packets.pop_front_if(|(due, _)| *due <= now) {
                packets.push((client.address, bytes));
            }
            while let Some((_, body)) = client.held.pickups.pop_front_if(|(due, _)| *due <= now) {
                pickups.push((client.address, body));
            }
        }
        for (address, bytes) in packets {
            self.hand_over(address, bytes);
        }
        for (address, body) in pickups {
            self.grant_pickup(address, &body);
        }
    }
}
