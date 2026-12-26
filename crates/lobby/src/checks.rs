use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;

use sf_protocol::MsgType;

const MOST_SOURCES: usize = 256;
const COLD_AFTER: f64 = 10.0;
const ALL: (usize, usize) = (0, 240);
const PLAYER_UPDATES: (usize, usize) = (1, 120);
const DAMAGE: (usize, usize) = (2, 30);
const OBJECTS: (usize, usize) = (3, 480);

#[derive(Default)]
struct Guard {
    last_second: [VecDeque<f64>; 4],
    touched: f64,
}

impl Guard {
    fn count(&mut self, now: f64, (window, limit): (usize, usize)) -> bool {
        let times = &mut self.last_second[window];
        while times.front().is_some_and(|at| now - at > 1.0) {
            times.pop_front();
        }
        times.push_back(now);
        times.len() > limit
    }
}

#[derive(Default)]
pub struct RateGuards {
    sources: HashMap<SocketAddr, Guard>,
}

impl RateGuards {
    pub fn exceeds_limits(&mut self, now: f64, from: SocketAddr, kind: MsgType) -> bool {
        if self.sources.len() >= MOST_SOURCES && !self.sources.contains_key(&from) {
            self.forget_before(now - COLD_AFTER);
            if self.sources.len() >= MOST_SOURCES {
                return true;
            }
        }
        let guard = self.sources.entry(from).or_default();
        guard.touched = now;
        let own_limit = match kind {
            MsgType::PLAYER_UPDATE => Some(PLAYER_UPDATES),
            MsgType::PLAYER_TOOK_DAMAGE => Some(DAMAGE),
            MsgType::OBJECT_UPDATE
            | MsgType::OBJECT_SPAWNED
            | MsgType::OBJECT_SIMPLE_DESTRUCTION
            | MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT
            | MsgType::OBJECT_DESTRUCTION_COLLISION
            | MsgType::OBJECT_HELLO => Some(OBJECTS),
            _ => None,
        };
        let too_many = guard.count(now, ALL);
        own_limit.is_some_and(|limit| guard.count(now, limit)) || too_many
    }

    pub fn forget_before(&mut self, oldest: f64) {
        self.sources.retain(|_, guard| guard.touched >= oldest);
    }
}
