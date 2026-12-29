use std::net::SocketAddr;

use sf_protocol::{MsgType, Packet};

use crate::lobby::{Datagram, Lobby, OPERATOR};

const LONGEST_BANNER: usize = 200;

impl Lobby {
    pub(crate) fn send(&mut self, to: SocketAddr, packet: Packet) {
        let bytes = packet.encode(self.unix);
        if let Some(bytes) = self.hold_if_early(to, packet.kind, bytes) {
            self.outgoing.push(Datagram { to, bytes });
        }
    }

    pub(crate) fn broadcast(&mut self, packet: Packet) {
        self.recorder.record(self.now, &packet);
        let targets = self.clients.recipients(false, 0, 0);
        for to in targets {
            self.send(to, packet);
        }
    }

    pub(crate) fn broadcast_except(&mut self, sender: SocketAddr, packet: Packet) {
        self.broadcast_where(packet, |address| address != sender);
    }

    fn broadcast_where(&mut self, packet: Packet, wanted: impl Fn(SocketAddr) -> bool) {
        self.recorder.record(self.now, &packet);
        let targets: Vec<_> = self.clients.joined().map(|client| client.address).filter(|to| wanted(*to)).collect();
        for to in targets {
            self.send(to, packet);
        }
    }

    pub(crate) fn broadcast_to_plugins(&mut self, packet: Packet) {
        self.recorder.record(self.now, &packet);
        let targets: Vec<_> = self.clients.joined().filter_map(|client| client.plugin).collect();
        for to in targets {
            self.send(to, packet);
        }
    }

    pub(crate) fn banner(&mut self, to: SocketAddr, text: &str) {
        if let Some(plugin) = self.clients.at(to).and_then(|client| client.plugin) {
            self.send(plugin, Packet::new(MsgType::ANNOUNCE, shortened(text).as_bytes()));
        }
    }

    pub(crate) fn tell(&mut self, to: SocketAddr, text: &str) {
        if to == OPERATOR {
            return self.operator_replies.push(text.to_owned());
        }
        let Some(client) = self.clients.at(to) else { return };
        if client.spectator {
            return self.banner(to, text);
        }
        let channel = client.event_channel();
        self.send(to, Packet::new(MsgType::PLAYER_TALKED, text.as_bytes()).on(channel));
    }

    pub(crate) fn announce(&mut self, text: &str) {
        self.log.push(text.to_owned());
        let players: Vec<_> = self.clients.players().map(|(_, client)| client.address).collect();
        for player in players {
            self.tell(player, text);
        }
        self.broadcast_to_plugins(Packet::new(MsgType::ANNOUNCE, shortened(text).as_bytes()));
    }

    pub(crate) fn kick(&mut self, address: SocketAddr) {
        self.send(address, Packet::new(MsgType::KICK_PLAYER, &[0]));
    }
}

fn shortened(text: &str) -> &str {
    text.char_indices().nth(LONGEST_BANNER).map_or(text, |(end, _)| &text[..end])
}
