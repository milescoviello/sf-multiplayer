use sf_maps::CallAction;

use super::Script;
use crate::moment::Moment;

const DIGITS: usize = 4;
/// The waits follow the real clock, which goes on while the engine sets up the digit it has just switched on. In the
/// recordings of maps, which only know their frames, that takes 1.9 to 3.1 ms.
const SECONDS_TO_SET_UP_A_DIGIT: f64 = 0.0025;

#[derive(Clone, Copy, Debug)]
enum Waits {
    Frames(u8),
    Until(f64),
}

#[derive(Clone, Copy, Debug)]
struct Count {
    next: usize,
    waits: Waits,
}

#[derive(Clone, Debug)]
pub struct CountDown {
    time_per_message: f32,
    counts: Vec<Count>,
}

impl Default for CountDown {
    fn default() -> Self {
        Self::new(0.3)
    }
}

impl CountDown {
    pub fn new(time_per_message: f32) -> Self {
        Self { time_per_message, counts: vec![] }
    }

    pub fn countdown(&mut self) {
        const FRAMES_BEFORE_THE_FIRST: u8 = 3;
        self.counts.push(Count { next: 0, waits: Waits::Frames(FRAMES_BEFORE_THE_FIRST) });
    }

    pub fn is_counting(&self) -> bool {
        !self.counts.is_empty()
    }

    pub fn count(&mut self, realtime_since_startup: f64) -> Vec<usize> {
        let mut shown = vec![];
        self.counts.retain_mut(|count| {
            match count.waits {
                Waits::Frames(left @ 2..) => count.waits = Waits::Frames(left - 1),
                Waits::Until(time) if realtime_since_startup < time => {}
                Waits::Frames(_) | Waits::Until(_) => {
                    shown.push(count.next);
                    count.next += 1;
                    count.waits = Waits::Until(realtime_since_startup + f64::from(self.time_per_message));
                }
            }
            count.next < DIGITS
        });
        shown
    }
}

#[derive(Clone)]
pub struct CountDownOfAMap {
    shows: [usize; DIGITS],
    count_down: CountDown,
    starts_to_count: bool,
    realtime_since_startup: f64,
}

impl CountDownOfAMap {
    pub fn new(shows: [usize; DIGITS], time_per_message: f32) -> Self {
        let count_down = CountDown::new(time_per_message);
        Self { shows, count_down, starts_to_count: false, realtime_since_startup: 0.0 }
    }
}

impl Script for CountDownOfAMap {
    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        self.starts_to_count |= action == CallAction::CountDown && moment.is_active();
    }

    fn after_the_updates(&mut self, moment: &mut Moment) {
        let told = moment.stage.realtime_seconds;
        self.realtime_since_startup += f64::from(told.unwrap_or(moment.frame().unscaled_seconds));
        for digit in self.count_down.count(self.realtime_since_startup) {
            moment.set_active(self.shows[digit], true);
            if told.is_none() {
                self.realtime_since_startup -= SECONDS_TO_SET_UP_A_DIGIT;
            }
        }
        if std::mem::take(&mut self.starts_to_count) {
            self.count_down.countdown();
        }
    }
}
