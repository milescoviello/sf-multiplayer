use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use sf_protocol::MsgType;

const RESEND: Duration = Duration::from_millis(250);
const ASKS_FOR_THE_ROUND_EVERY: Duration = Duration::from_secs(1);
const NO_ECHO_AFTER: Duration = Duration::from_millis(500);
const ANSWERED: [MsgType; 4] = [
    MsgType::CLIENT_REQUESTING_ACCEPTING,
    MsgType::CLIENT_REQUESTING_INDEX,
    MsgType::CLIENT_REQUESTING_TO_SPAWN,
    MsgType::CLIENT_READY_UP,
];

#[derive(Debug)]
struct Waiting {
    datagram: Vec<u8>,
    every: Duration,
    next: Instant,
}

impl Waiting {
    fn new(datagram: Vec<u8>, every: Duration) -> Self {
        Self { datagram, every, next: Instant::now() + every }
    }
}

/// Steam delivers what the game sends as reliable, UDP does not. Without the answer to one of these the game waits
/// forever, and without its echo from the server nobody dies.
#[derive(Debug, Default)]
pub struct Repeated {
    select: Option<Waiting>,
    steps: BTreeMap<u8, Waiting>,
    deaths: BTreeMap<u8, Waiting>,
    round: Option<Waiting>,
}

impl Repeated {
    pub fn select(&mut self, datagram: Vec<u8>) {
        self.select = Some(Waiting::new(datagram, RESEND));
    }

    pub fn is_selected(&mut self) -> bool {
        self.select.take().is_some()
    }

    pub fn was_sent(&mut self, kind: MsgType, datagram: Vec<u8>) {
        if ANSWERED.contains(&kind) {
            self.steps.insert(kind.0, Waiting::new(datagram, RESEND));
        }
    }

    pub fn is_answered(&mut self, kind: MsgType) -> bool {
        self.steps.remove(&kind.0).is_some()
    }

    /// The server tells of a new map once. Who missed that hears of it only as the answer to being ready for the old one.
    pub fn ask_for_the_round(&mut self, ready: Vec<u8>) {
        self.round = Some(Waiting::new(ready, ASKS_FOR_THE_ROUND_EVERY));
    }

    pub fn round_has_begun(&mut self) {
        if let Some(ready) = self.steps.remove(&MsgType::CLIENT_READY_UP.0) {
            self.ask_for_the_round(ready.datagram);
        }
    }

    pub fn death_was_sent(&mut self, channel: u8, datagram: Vec<u8>) {
        self.deaths.insert(channel, Waiting::new(datagram, NO_ECHO_AFTER));
    }

    pub fn death_is_heard(&mut self, channel: u8) {
        self.deaths.remove(&channel);
    }

    pub fn forget_the_last_round(&mut self) {
        self.is_answered(MsgType::CLIENT_READY_UP);
        self.deaths.clear();
        self.round = None;
    }

    pub fn due(&mut self, now: Instant) -> Vec<Vec<u8>> {
        let waiting = self
            .select
            .iter_mut()
            .chain(self.steps.values_mut())
            .chain(self.deaths.values_mut())
            .chain(&mut self.round);
        let due = waiting.filter(|own| now >= own.next).map(|own| {
            own.next = now + own.every;
            own.datagram.clone()
        });
        due.collect()
    }
}
