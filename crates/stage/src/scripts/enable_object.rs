use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct EnableObject {
    pub delay: f32,
    pub go: usize,
    pub is_destroyed: bool,
}

impl Script for EnableObject {
    fn update(&mut self, moment: &mut Moment) {
        if self.is_destroyed {
            return;
        }
        self.delay -= moment.seconds;
        if self.delay <= 0.0 {
            moment.set_active(self.go, true);
            self.is_destroyed = true;
        }
    }
}
