use super::Script;
use crate::level::Moment;

#[derive(Clone)]
pub struct Blinker {
    pub node: usize,
    pub on_seconds: f32,
    pub off_seconds: f32,
    pub counter: f32,
    pub is_on: bool,
}

impl Script for Blinker {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
        if self.counter > self.on_seconds && self.is_on {
            self.switch(false, moment);
        }
        if self.counter > self.off_seconds && !self.is_on {
            self.switch(true, moment);
        }
    }
}

impl Blinker {
    fn switch(&mut self, on: bool, moment: &mut Moment) {
        (self.counter, self.is_on) = (0.0, on);
        moment.set_active(self.node, on);
    }
}
