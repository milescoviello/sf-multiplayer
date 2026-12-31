use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct BlinkObject {
    obj: usize,
    time_on: f32,
    time_off: f32,
    counter: f32,
    is_on: bool,
}

impl BlinkObject {
    pub fn new(obj: usize, time_on: f32, time_off: f32) -> Self {
        Self { obj, time_on, time_off, counter: 0.0, is_on: false }
    }
}

impl Script for BlinkObject {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
        if self.counter > self.time_on && self.is_on {
            (self.counter, self.is_on) = (0.0, false);
            moment.set_active(self.obj, false);
        }
        if self.counter > self.time_off && !self.is_on {
            (self.counter, self.is_on) = (0.0, true);
            moment.set_active(self.obj, true);
        }
    }
}
