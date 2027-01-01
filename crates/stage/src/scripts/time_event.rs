use sf_maps::{Call, CallAction};

use super::{LONGEST_FRAME, Script};
use crate::moment::Moment;

#[derive(Clone)]
pub struct TimeEvent {
    pub time: f32,
    pub event: Vec<Call>,
    pub repeat: bool,
    pub counter: f32,
    pub disable_after: f32,
    pub can_only_be_called_once: bool,
    pub called: bool,
    pub enabled: bool,
}

impl TimeEvent {
    fn go(&mut self, moment: &mut Moment) {
        if !self.can_only_be_called_once || !self.called {
            moment.asked.extend(self.event.iter().cloned());
            self.called = true;
            self.enabled = false;
        }
    }

    fn stop(&mut self) {
        self.enabled = false;
    }

    fn stop_and_hide(&mut self, moment: &mut Moment) {
        moment.set_active(moment.node, false);
        self.enabled = false;
    }
}

impl Script for TimeEvent {
    fn update(&mut self, moment: &mut Moment) {
        if !self.enabled {
            return;
        }
        let seconds = moment.seconds.clamp(0.0, LONGEST_FRAME);
        self.counter += seconds;
        self.disable_after -= seconds;
        if self.disable_after >= 0.0 && self.counter > self.time {
            moment.asked.extend(self.event.iter().cloned());
            self.called = true;
            if self.repeat {
                self.counter = 0.0;
            } else {
                self.enabled = false;
            }
        }
    }

    fn set_counter(&mut self, seconds: f32) {
        if self.enabled {
            self.counter = seconds;
        }
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        match action {
            CallAction::FireTimeEvent => self.go(moment),
            CallAction::StopTimeEvent => self.stop(),
            CallAction::StopAndHideTimeEvent => self.stop_and_hide(moment),
            _ => {}
        }
    }
}
