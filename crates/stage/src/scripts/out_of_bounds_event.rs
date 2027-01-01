use sf_maps::{Call, CallAction};

use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct OutOfBoundsEvent {
    pub event: Vec<Call>,
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub has_called_event: bool,
}

impl OutOfBoundsEvent {
    fn go(&mut self, moment: &mut Moment) {
        if !self.has_called_event {
            moment.asked.extend(self.event.iter().cloned());
            self.has_called_event = true;
        }
    }
}

impl Script for OutOfBoundsEvent {
    fn update(&mut self, moment: &mut Moment) {
        let at = moment.position(moment.node);
        let ([left, bottom], [right, top]) = (self.min, self.max);
        if !self.has_called_event && (at.z > right || at.y > top || at.z < left || at.y < bottom) {
            self.go(moment);
        }
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if action == CallAction::GoOutOfBounds {
            self.go(moment);
        }
    }
}
