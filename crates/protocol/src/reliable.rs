use std::collections::BTreeMap;

use crate::packet::timestamp_of;
use crate::wire::{Reader, Writer};
use crate::{MsgType, Packet};

const FIRST_NUMBER: u32 = 0;
const FIRST_WAIT_SECONDS: f64 = 0.25;
const SHORTEST_WAIT_SECONDS: f64 = 0.05;
const LONGEST_WAIT_SECONDS: f64 = 1.0;
const MOST_BYTES_AHEAD: usize = 65_536;

#[derive(Debug)]
struct Sent {
    datagram: Vec<u8>,
    at: f64,
    due: f64,
    is_repeated: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Arrived {
    pub datagrams: Vec<Vec<u8>>,
    pub answer: Option<Vec<u8>>,
}

/// Steam brings what the game sends as reliable once and in the order of sending, over all channels. UDP does neither.
#[derive(Debug)]
pub struct Stream {
    connection: u32,
    next_number: u32,
    sent: BTreeMap<u32, Sent>,
    expected: u32,
    ahead: BTreeMap<u32, Vec<u8>>,
    round_trip: Option<RoundTrip>,
    wait: f64,
}

#[derive(Clone, Copy, Debug)]
struct RoundTrip {
    mean: f64,
    spread: f64,
}

impl Stream {
    pub fn new(connection: u32) -> Self {
        Self {
            connection,
            next_number: FIRST_NUMBER,
            sent: BTreeMap::new(),
            expected: FIRST_NUMBER,
            ahead: BTreeMap::new(),
            round_trip: None,
            wait: FIRST_WAIT_SECONDS,
        }
    }

    pub fn begun_by(body: &[u8]) -> Option<Self> {
        let mut body = Reader::new(body);
        let (connection, number) = (body.u32()?, body.u32()?);
        (number == FIRST_NUMBER).then(|| Self::new(connection))
    }

    pub fn is_of(&self, body: &[u8]) -> bool {
        Reader::new(body).u32() == Some(self.connection)
    }

    pub fn send(&mut self, now: f64, datagram: &[u8]) -> Vec<u8> {
        let mut body = Writer::with_capacity(2 * size_of::<u32>() + datagram.len());
        body.u32(self.connection).u32(self.next_number).bytes(datagram);
        let time = timestamp_of(datagram).unwrap_or_default();
        let datagram = Packet::new(MsgType::RELIABLE, &body.finish()).encode(time);
        let sent = Sent { datagram: datagram.clone(), at: now, due: now + self.wait, is_repeated: false };
        self.sent.insert(self.next_number, sent);
        self.next_number += 1;
        datagram
    }

    pub fn hear(&mut self, body: &[u8], unix_seconds: u32) -> Arrived {
        let mut body = Reader::new(body);
        let (Some(connection), Some(number)) = (body.u32(), body.u32()) else { return Arrived::default() };
        if connection != self.connection {
            return Arrived::default();
        }
        if number >= self.expected {
            let bytes_ahead: usize = self.ahead.values().map(Vec::len).sum();
            if number > self.expected && bytes_ahead + body.rest().len() > MOST_BYTES_AHEAD {
                return Arrived::default();
            }
            self.ahead.insert(number, body.rest().to_vec());
        }
        let mut datagrams = vec![];
        while let Some(datagram) = self.ahead.remove(&self.expected) {
            datagrams.push(datagram);
            self.expected += 1;
        }
        let mut answer = Writer::default();
        answer.u32(connection).u32(self.expected).u32(number);
        let answer = Packet::new(MsgType::RELIABLE_HEARD, &answer.finish()).encode(unix_seconds);
        Arrived { datagrams, answer: Some(answer) }
    }

    /// What was sent before a message that has arrived has probably been lost and need not wait its time.
    pub fn was_heard(&mut self, now: f64, body: &[u8]) {
        let mut body = Reader::new(body);
        let (Some(connection), Some(expected), Some(number)) = (body.u32(), body.u32(), body.u32()) else { return };
        if connection != self.connection {
            return;
        }
        if let Some(sent) = self.sent.remove(&number)
            && !sent.is_repeated
        {
            self.note_the_round_trip(now - sent.at);
        }
        self.sent.retain(|number, _| *number >= expected);
        for (_, sent) in self.sent.range_mut(..number).filter(|(_, sent)| !sent.is_repeated) {
            sent.due = now;
        }
    }

    /// RFC 6298
    fn note_the_round_trip(&mut self, seconds: f64) {
        let round_trip = self.round_trip.map_or(RoundTrip { mean: seconds, spread: seconds / 2.0 }, |own| RoundTrip {
            mean: own.mean * 0.875 + seconds * 0.125,
            spread: own.spread * 0.75 + (own.mean - seconds).abs() * 0.25,
        });
        self.round_trip = Some(round_trip);
        self.wait = (round_trip.mean + 4.0 * round_trip.spread).clamp(SHORTEST_WAIT_SECONDS, LONGEST_WAIT_SECONDS);
    }

    pub fn due(&mut self, now: f64) -> Vec<Vec<u8>> {
        let due: Vec<&mut Sent> = self.sent.values_mut().filter(|sent| sent.due <= now).collect();
        if due.iter().any(|sent| sent.is_repeated) || (self.round_trip.is_none() && !due.is_empty()) {
            self.wait = (self.wait * 2.0).min(LONGEST_WAIT_SECONDS);
        }
        let again = |sent: &mut Sent| {
            (sent.is_repeated, sent.due) = (true, now + self.wait);
            sent.datagram.clone()
        };
        due.into_iter().map(again).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    fn body(datagram: &[u8]) -> &[u8] {
        Packet::parse(datagram).expect("a packet").body
    }

    #[test]
    fn what_is_lost_or_overtaken_arrives_once_and_in_order() {
        const DELAY: f64 = 0.1;
        let mut random = 1_u32;
        let mut luck = || {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(random >> 16) / 65_536.0
        };
        let (mut near, mut far) = (Stream::new(7), None::<Stream>);
        let (mut to_far, mut to_near, mut arrived) = (Vec::<(f64, Vec<u8>)>::new(), Vec::new(), vec![]);
        for frame in 0..3_000_u32 {
            let now = f64::from(frame) * FRAME;
            let fresh =
                (frame < 1_000).then(|| near.send(now, &Packet::new(MsgType::PING, &frame.to_le_bytes()).encode(0)));
            for datagram in fresh.into_iter().chain(near.due(now)) {
                to_far.extend((luck() > 0.3).then(|| (now + DELAY * (1.0 + luck()), datagram)));
            }
            for (_, datagram) in to_far.extract_if(.., |(at, _)| *at <= now) {
                let Some(far) = far.as_mut() else {
                    far = Stream::begun_by(body(&datagram));
                    continue;
                };
                let Arrived { datagrams, answer } = far.hear(body(&datagram), 0);
                arrived.extend(datagrams);
                to_near.extend((luck() > 0.3).then_some(answer).flatten().map(|answer| (now + DELAY, answer)));
            }
            for (_, answer) in to_near.extract_if(.., |(at, _)| *at <= now) {
                near.was_heard(now, body(&answer));
            }
        }
        let numbers: Vec<u32> = arrived.iter().filter_map(|datagram| Reader::new(body(datagram)).u32()).collect();
        assert_eq!(numbers, (0..1_000).collect::<Vec<_>>());
        assert_eq!(near.sent.len(), 0);
    }

    #[test]
    fn a_quiet_line_repeats_nothing() {
        let (mut near, mut far) = (Stream::new(7), Stream::new(7));
        for message in 0..100 {
            let now = f64::from(message);
            let sent = near.send(now, &Packet::new(MsgType::PING, &[]).encode(0));
            let answer = far.hear(body(&sent), 0).answer.expect("an answer");
            near.was_heard(now + 0.2, body(&answer));
            assert_eq!(near.due(now + 0.9).len(), 0);
        }
    }

    #[test]
    fn another_connection_is_not_heard() {
        let (mut old, mut new) = (Stream::new(7), Stream::new(8));
        let sent = old.send(0.0, &Packet::new(MsgType::PING, &[]).encode(0));
        assert_eq!(new.hear(body(&sent), 0), Arrived::default());
        assert!(!new.is_of(body(&sent)) && old.is_of(body(&sent)));
        let second = old.send(0.0, &Packet::new(MsgType::PING, &[]).encode(0));
        assert!(Stream::begun_by(body(&sent)).is_some() && Stream::begun_by(body(&second)).is_none());
    }
}
