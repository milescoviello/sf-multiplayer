use sf_maps::Call;

use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct AnyInputEvent {
    pub any_input_event: Vec<Call>,
    pub frames: i32,
    pub enabled: bool,
}

impl AnyInputEvent {
    pub fn is_invoked(&mut self, was_pressed: bool) -> bool {
        const FRAMES_BEFORE_IT_LISTENS: i32 = 5;
        let is_invoked = was_pressed && self.frames > FRAMES_BEFORE_IT_LISTENS;
        self.enabled &= !is_invoked;
        self.frames += 1;
        is_invoked
    }
}

impl Script for AnyInputEvent {
    fn update(&mut self, moment: &mut Moment) {
        if self.enabled && self.is_invoked(moment.stage.any_input) {
            moment.asked.extend(self.any_input_event.iter().cloned());
        }
    }
}
