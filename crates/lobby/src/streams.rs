use std::collections::HashMap;
use std::net::SocketAddr;

use sf_protocol::Packet;
use sf_protocol::reliable::{Arrived, Stream};

use crate::lobby::{Datagram, Lobby};

const MOST_STREAMS: usize = 256;

struct Open {
    stream: Stream,
    last_heard: f64,
}

/// A client that is older than the streams never begins one and gets every message as it is.
#[derive(Default)]
pub struct Streams {
    by_address: HashMap<SocketAddr, Open>,
}

impl Streams {
    fn hear(&mut self, now: f64, unix_seconds: u32, from: SocketAddr, body: &[u8]) -> Arrived {
        if !self.by_address.get(&from).is_some_and(|open| open.stream.is_of(body)) {
            if self.by_address.len() >= MOST_STREAMS && !self.by_address.contains_key(&from) {
                return Arrived::default();
            }
            let Some(stream) = Stream::begun_by(body) else { return Arrived::default() };
            self.by_address.insert(from, Open { stream, last_heard: now });
        }
        let Some(open) = self.by_address.get_mut(&from) else { return Arrived::default() };
        open.last_heard = now;
        open.stream.hear(body, unix_seconds)
    }

    pub fn was_heard(&mut self, now: f64, from: SocketAddr, body: &[u8]) {
        if let Some(open) = self.by_address.get_mut(&from) {
            open.last_heard = now;
            open.stream.was_heard(now, body);
        }
    }

    fn wrap(&mut self, now: f64, to: SocketAddr, datagram: Vec<u8>) -> Vec<u8> {
        let may_be_lost = Packet::parse(&datagram).is_none_or(|packet| packet.kind.may_be_lost());
        match self.by_address.get_mut(&to) {
            Some(open) if !may_be_lost => open.stream.send(now, &datagram),
            _ => datagram,
        }
    }

    pub fn moved(&mut self, old: SocketAddr, new: SocketAddr) {
        if let Some(open) = self.by_address.remove(&old) {
            self.by_address.insert(new, open);
        }
    }

    pub fn forget_strangers_before(&mut self, oldest: f64, is_client: impl Fn(SocketAddr) -> bool) {
        self.by_address.retain(|address, open| is_client(*address) || open.last_heard >= oldest);
    }
}

impl Lobby {
    pub(crate) fn receive_in_order(&mut self, from: SocketAddr, body: &[u8]) {
        let Arrived { datagrams, answer } = self.streams.hear(self.now, self.unix, from, body);
        self.outgoing.extend(answer.map(|bytes| Datagram { to: from, bytes }));
        for datagram in datagrams {
            self.receive_one(from, &datagram);
        }
    }

    pub(crate) fn hand_over(&mut self, to: SocketAddr, datagram: Vec<u8>) {
        let bytes = self.streams.wrap(self.now, to, datagram);
        self.outgoing.push(Datagram { to, bytes });
    }

    pub(crate) fn tick_streams(&mut self) {
        for (to, open) in &mut self.streams.by_address {
            self.outgoing.extend(open.stream.due(self.now).into_iter().map(|bytes| Datagram { to: *to, bytes }));
        }
    }
}
