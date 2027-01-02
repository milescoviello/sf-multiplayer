use std::collections::HashMap;
use std::net::SocketAddr;

use sf_protocol::wire::Reader;
use sf_protocol::{MsgType, Packet};

use crate::clients::Token;
use crate::lobby::Lobby;

const RESEND_TOKEN_AFTER: f64 = 3.0;
const GIVE_UP_ON_TOKEN_AFTER: f64 = 60.0;
const MOST_STRANGERS: usize = 256;
const VERSION_DUE_AFTER: f64 = 15.0;
const KICK_OUTDATED_AFTER: f64 = 8.0;

#[derive(Default)]
pub struct Strangers {
    answered: HashMap<SocketAddr, f64>,
}

impl Strangers {
    fn may_answer(&mut self, now: f64, address: SocketAddr) -> bool {
        if self.answered.get(&address).is_some_and(|at| now - at < 1.0) {
            return false;
        }
        if self.answered.len() >= MOST_STRANGERS {
            self.answered.clear();
        }
        self.answered.insert(address, now);
        true
    }
}

impl Lobby {
    pub(crate) fn issue_token(&mut self, to: SocketAddr) {
        let value = self.random.u32(1..);
        let sent_at = self.now;
        if let Some(client) = self.clients.at_mut(to) {
            client.token = Some(Token { value, confirmed: false, sent_at });
            client.plugin_proven = false;
        }
        self.send_token(to);
    }

    fn send_token(&mut self, to: SocketAddr) {
        let now = self.now;
        let Some(client) = self.clients.at_mut(to) else { return };
        let Some(token) = &mut client.token else { return };
        token.sent_at = now;
        let (value, steam_id) = (token.value.to_le_bytes(), client.steam_id);
        self.send(to, Packet::new(MsgType::SESSION_TOKEN, &value).from_user(steam_id));
    }

    pub(crate) fn tick_tokens(&mut self) {
        let now = self.now;
        let waiting = |client: &&crate::clients::Client| {
            let recent = client.joined_at.is_some_and(|joined| now - joined < GIVE_UP_ON_TOKEN_AFTER);
            recent && client.token.is_some_and(|token| !token.confirmed && now - token.sent_at > RESEND_TOKEN_AFTER)
        };
        let due: Vec<_> = self.clients.iter().filter(waiting).map(|client| client.address).collect();
        for address in due {
            self.send_token(address);
        }
    }

    pub(crate) fn game_hello(&mut self, from: SocketAddr, body: &[u8]) {
        let mut reader = Reader::new(body);
        let (Some(steam_id), Some(token)) = (reader.u64(), reader.u32()) else { return };
        let now = self.now;
        let Some(client) = self.clients.with_token(steam_id, token) else {
            if self.strangers.may_answer(now, from) {
                self.send(from, Packet::new(MsgType::SESSION_UNKNOWN, &[]).from_user(steam_id));
            }
            return;
        };
        client.token = client.token.map(|token| Token { confirmed: true, ..token });
        client.last_seen = now;
        let old = client.address;
        if old != from
            && let Some(mut moved) = self.clients.remove(old)
        {
            moved.address = from;
            self.clients.add(moved);
            self.playback.viewer_moved(old, from);
            self.streams.moved(old, from);
        }
    }

    pub(crate) fn client_version(&mut self, from: SocketAddr, body: &[u8]) {
        let mut reader = Reader::new(body);
        let (Some(steam_id), Some(length)) = (reader.u64(), reader.u8()) else { return };
        let Some(version) = reader.bytes(length as usize).filter(|text| (1..=32).contains(&text.len())) else {
            return;
        };
        let version = String::from_utf8_lossy(version).into_owned();
        if let Some(client) = reader.u32().and_then(|token| self.clients.with_token(steam_id, token)) {
            client.token = client.token.map(|token| Token { confirmed: true, ..token });
            client.plugin = Some(from);
            client.plugin_proven = true;
        }
        let known = |client: &&mut crate::clients::Client| {
            client.steam_id == steam_id && (client.plugin == Some(from) || client.address.ip() == from.ip())
        };
        for client in self.clients.iter_mut().filter(known) {
            client.version = Some(version.clone());
        }
    }

    pub(crate) fn tick_versions(&mut self) {
        if self.playback.is_on() {
            return;
        }
        let now = self.now;
        let kicked: Vec<_> =
            self.clients.iter_mut().filter(|client| client.kick_at.is_some_and(|at| now >= at)).collect();
        let kicked: Vec<_> = kicked.into_iter().map(|client| (client.kick_at.take(), client.address).1).collect();
        for address in kicked {
            self.kick(address);
        }
        let mut outdated = Vec::new();
        for client in self.clients.iter_mut().filter(|client| !client.version_checked) {
            let Some(joined) = client.joined_at else { continue };
            if client.version.is_none() && now - joined < VERSION_DUE_AFTER {
                continue;
            }
            client.version_checked = true;
            let current =
                client.version.as_deref().is_some_and(|version| at_least(version, &self.settings.minimum_client));
            if !current {
                client.kick_at = self.settings.comp.is_some().then_some(now + KICK_OUTDATED_AFTER);
                outdated.push((client.address, client.version.clone()));
            }
        }
        for (address, version) in outdated {
            self.warn_outdated(address, version.as_deref());
        }
    }

    fn warn_outdated(&mut self, address: SocketAddr, version: Option<&str>) {
        let text = format!(
            "Your sf-multiplayer client is out of date ({}; this server needs {}). Start the game with the \"Stick \
             Fight Online\" shortcut: it updates itself.",
            version.unwrap_or("before 0.7.0"),
            self.settings.minimum_client
        );
        self.tell(address, &text);
        if self.settings.comp.is_some() {
            let banner = "COMP needs the current client: restart with the \"Stick Fight Online\" shortcut to update.";
            self.banner(address, banner);
        } else {
            self.banner(address, &text);
        }
    }

    pub(crate) fn player_input(&mut self, from: SocketAddr, body: &[u8]) {
        let mut reader = Reader::new(body);
        let (Some(sequence), Some(slot)) = (reader.u32(), reader.u8()) else { return };
        let axes = [reader.f32(), reader.f32(), reader.f32(), reader.f32()];
        if axes.iter().any(|axis| axis.is_none_or(|value| !(-1.5..=1.5).contains(&value))) || reader.u32().is_none() {
            return;
        }
        let now = self.now;
        let Some(client) = self.clients.in_slot_mut(slot) else { return };
        let owns_slot = match client.plugin {
            Some(plugin) if client.plugin_proven => plugin == from,
            _ => client.address.ip() == from.ip(),
        };
        if !owns_slot {
            return;
        }
        if let Some(player) = client.player_mut(slot) {
            player.last_input = sequence;
        }
        client.last_seen = now;
        if client.plugin.replace(from) != Some(from) {
            self.send_keyframe(from);
        }
    }
}

fn at_least(version: &str, minimum: &str) -> bool {
    let numbers = |text: &str| -> Vec<u32> { text.split('.').map(|part| part.parse().unwrap_or(0)).collect() };
    let (mut version, mut minimum) = (numbers(version), numbers(minimum));
    let parts = version.len().max(minimum.len());
    version.resize(parts, 0);
    minimum.resize(parts, 0);
    version >= minimum
}

#[cfg(test)]
mod tests {
    use super::at_least;

    #[test]
    fn versions_compare_by_number() {
        assert!(at_least("0.7.16", "0.7.2"));
        assert!(at_least("0.7", "0.7.0"));
        assert!(!at_least("0.6.9", "0.7.0"));
        assert!(!at_least("junk", "0.7.0"));
    }
}
