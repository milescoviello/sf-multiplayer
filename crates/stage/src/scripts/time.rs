use sf_maps::{Call, CallAction};
use sf_physics::math::Vec3;

use super::{LONGEST_FRAME, Script};
use crate::level::Moment;

#[derive(Clone)]
pub struct Timer {
    pub seconds: f32,
    pub calls: Vec<Call>,
    pub repeats: bool,
    pub ends_after: f32,
    pub fires_once: bool,
    pub is_on: bool,
    pub counter: f32,
    pub has_fired: bool,
}

impl Timer {
    fn fire(&mut self, moment: &mut Moment) {
        moment.asked.extend(self.calls.iter().cloned());
        self.has_fired = true;
    }
}

impl Script for Timer {
    fn update(&mut self, moment: &mut Moment) {
        if !self.is_on {
            return;
        }
        let seconds = moment.seconds.clamp(0.0, LONGEST_FRAME);
        self.counter += seconds;
        self.ends_after -= seconds;
        if self.ends_after >= 0.0 && self.counter > self.seconds {
            self.fire(moment);
            (self.counter, self.is_on) = (0.0, self.repeats);
        }
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        match action {
            CallAction::FireTimeEvent if !self.fires_once || !self.has_fired => {
                self.fire(moment);
                self.is_on = false;
            }
            CallAction::StopTimeEvent => self.is_on = false,
            _ => {}
        }
    }
}

#[derive(Clone)]
pub struct Expiry {
    pub seconds_left: f32,
}

impl Script for Expiry {
    fn update(&mut self, moment: &mut Moment) {
        self.seconds_left -= moment.seconds;
        if self.seconds_left < 0.0 {
            moment.destroy(moment.node);
        }
    }
}

#[derive(Clone)]
pub struct Shrinking {
    pub seconds: f32,
    pub left: f32,
    pub start: Vec3,
}

impl Script for Shrinking {
    fn update(&mut self, moment: &mut Moment) {
        self.left -= moment.seconds / self.seconds;
        moment.set_scale(moment.node, self.start * self.left);
        if self.left < 0.0 {
            moment.destroy(moment.node);
        }
    }
}
