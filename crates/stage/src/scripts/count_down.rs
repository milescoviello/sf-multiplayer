use sf_maps::CallAction;

use super::Script;
use crate::moment::Moment;

const FRAMES_BEFORE_THE_FIRST: u8 = 3;
/// The waits follow the real clock, which goes on while the engine sets up the digit it has just switched on. In the
/// recordings that takes 1.9 to 3.1 ms.
const SECONDS_TO_SET_UP_A_DIGIT: f64 = 0.0025;

#[derive(Clone)]
pub struct CountDown {
    shows: [usize; 4],
    seconds_each: f32,
    waits: Option<Waits>,
}

#[derive(Clone, Copy)]
struct Waits {
    shown: usize,
    frames: u8,
    seconds: f64,
}

impl CountDown {
    pub fn new(shows: [usize; 4], seconds_each: f32) -> Self {
        Self { shows, seconds_each, waits: None }
    }
}

impl Script for CountDown {
    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if action == CallAction::CountDown && moment.is_active() {
            self.waits = Some(Waits { shown: 0, frames: FRAMES_BEFORE_THE_FIRST + 1, seconds: 0.0 });
        }
    }

    fn after_the_updates(&mut self, moment: &mut Moment) {
        let Some(waits) = &mut self.waits else { return };
        waits.frames = waits.frames.saturating_sub(1);
        waits.seconds -= f64::from(moment.frame().unscaled_seconds);
        if waits.frames > 0 || waits.seconds > 0.0 {
            return;
        }
        moment.set_active(self.shows[waits.shown], true);
        waits.shown += 1;
        waits.seconds = f64::from(self.seconds_each) + SECONDS_TO_SET_UP_A_DIGIT;
        if waits.shown == self.shows.len() {
            self.waits = None;
        }
    }
}
