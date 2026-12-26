use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(10 * 60);
const LINES_PER_WINDOW: u32 = 20;
const MAX_TRACKED: usize = 4096;

#[derive(Default)]
pub struct DiagLimiter {
    seen: HashMap<IpAddr, (Instant, u32)>,
}

impl DiagLimiter {
    pub fn allow(&mut self, now: Instant, ip: IpAddr) -> bool {
        if self.seen.len() > MAX_TRACKED {
            self.seen.clear();
        }
        let (started, lines) = self.seen.entry(ip).or_insert((now, 0));
        if now.duration_since(*started) > WINDOW {
            (*started, *lines) = (now, 0);
        }
        *lines += 1;
        *lines <= LINES_PER_WINDOW
    }
}
