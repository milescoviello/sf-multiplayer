use std::collections::VecDeque;

use glam::Vec2;

const KEPT: usize = 6;
const CORRECTION_PER_STEP: f32 = 1.0 / 6.0;
const STALE_AFTER: f64 = 0.15;
const LONGEST_PROJECTION: f64 = 0.05;
const LONGEST_PROJECTION_BY_CLOCK: f64 = 0.07;

/// Updates land unevenly over the internet. Moving a sixth of the way in every step, towards the newest place carried on
/// by its speed, was measured at about a quarter of the jitter of the game's one move per update.
#[derive(Clone, Debug, Default)]
pub struct Track {
    known: VecDeque<(f64, Vec2)>,
    speed: Vec2,
    arrived: f64,
    clock: Option<Clock>,
}

#[derive(Clone, Copy, Debug)]
struct Clock {
    last: u16,
    sent: f64,
    least_delay: f64,
}

impl Track {
    pub fn hear(&mut self, place: Vec2, sent: Option<u16>, now: f64) {
        const LONG_GAP: f64 = 0.25;
        const FARTHEST: f32 = 6.0;
        let starts_over = self.known.back().is_none_or(|(_, last)| last.distance(place) > FARTHEST)
            || now - self.arrived > LONG_GAP
            || sent.is_some() != self.clock.is_some();
        if starts_over {
            *self = Self::default();
        }
        let Some(at) = self.time_of(sent, now) else { return };
        self.known.push_back((at, place));
        if self.known.len() > KEPT {
            self.known.pop_front();
        }
        self.arrived = now;
        self.measure_the_speed();
    }

    fn time_of(&mut self, sent: Option<u16>, now: f64) -> Option<f64> {
        const FOLLOWS_A_SLOWER_PATH: f64 = 0.005;
        const OLDER: u16 = 1 << 15;
        let Some(sent) = sent else { return Some(now) };
        let Some(clock) = &mut self.clock else {
            self.clock = Some(Clock { last: sent, sent: 0.0, least_delay: now });
            return Some(0.0);
        };
        let passed = sent.wrapping_sub(clock.last);
        if passed >= OLDER {
            return None;
        }
        (clock.last, clock.sent) = (sent, clock.sent + f64::from(passed) / 1000.0);
        let delay = now - clock.sent;
        clock.least_delay = if delay < clock.least_delay {
            delay
        } else {
            clock.least_delay + (delay - clock.least_delay) * FOLLOWS_A_SLOWER_PATH
        };
        Some(clock.sent)
    }

    fn measure_the_speed(&mut self) {
        const SHORTEST: f64 = 0.03;
        const FASTEST: f32 = 30.0;
        let Some(((first, from), (last, to))) = self.known.front().zip(self.known.back()) else { return };
        if last - first >= SHORTEST {
            let speed = (*to - *from) / (last - first) as f32;
            if speed.length() < FASTEST {
                self.speed = speed;
            }
        }
    }

    pub fn correction(&self, middle: Vec2, now: f64) -> Vec2 {
        let age = now - self.arrived;
        let Some((_, place)) = self.known.back().filter(|_| age <= STALE_AFTER) else { return Vec2::ZERO };
        let projection = match self.clock {
            Some(clock) => {
                let late = (self.arrived - clock.least_delay - clock.sent).max(0.0);
                (age + late).clamp(0.0, LONGEST_PROJECTION_BY_CLOCK)
            }
            None => age.min(LONGEST_PROJECTION),
        };
        (*place + self.speed * projection as f32 - middle) * CORRECTION_PER_STEP
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::Track;

    const STEP: f64 = 1.0 / 60.0;
    const SPEED: f32 = 6.0;

    fn jitter(arrivals: impl Fn(u32) -> f64, by_clock: bool) -> f32 {
        let mut track = Track::default();
        let (mut middle, mut last_move, mut jitter, mut next) = (Vec2::ZERO, 0.0, 0.0, 0_u32);
        for step in 0..600 {
            let now = f64::from(step) * STEP;
            while arrivals(next) <= now {
                let sent = f64::from(next) * 0.02;
                let stamp = by_clock.then_some((sent * 1000.0) as u16);
                track.hear(Vec2::new(0.0, SPEED * sent as f32), stamp, now);
                next += 1;
            }
            let before = middle;
            middle += track.correction(middle, now);
            let moved = (middle - before).length();
            if step > 120 {
                jitter += (moved - last_move).abs() / 480.0;
            }
            last_move = moved;
        }
        assert!((middle.y - SPEED * 10.0).abs() < 1.5, "it is at {middle}");
        jitter / (SPEED * STEP as f32)
    }

    #[test]
    fn a_player_with_an_uneven_connection_still_moves_evenly() {
        let even = |index: u32| 0.04 + f64::from(index) * 0.02;
        let uneven = |index: u32| even(index) + f64::from(index * 7919 % 50) / 1000.0;
        assert!(jitter(even, true) < 0.05, "even: {}", jitter(even, true));
        assert!(jitter(uneven, true) < 0.12, "uneven, by the sender's clock: {}", jitter(uneven, true));
        assert!(jitter(uneven, false) < 0.25, "uneven: {}", jitter(uneven, false));
    }

    #[test]
    fn a_silent_player_is_left_alone_and_a_new_place_starts_over() {
        let mut track = Track::default();
        track.hear(Vec2::ZERO, None, 0.0);
        track.hear(Vec2::Y * 0.1, None, 0.05);
        assert_ne!(track.correction(Vec2::ZERO, 0.06), Vec2::ZERO);
        assert_eq!(track.correction(Vec2::ZERO, 0.3), Vec2::ZERO);
        track.hear(Vec2::Y * 50.0, None, 0.31);
        assert!((track.correction(Vec2::ZERO, 0.31) - Vec2::Y * 50.0 / 6.0).length() < 1e-4);
    }
}
