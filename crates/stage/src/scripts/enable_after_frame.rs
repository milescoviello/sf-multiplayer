use super::Script;
use super::coroutines::{Coroutines, Yield};
use crate::moment::Moment;

#[derive(Clone)]
pub struct EnableAfterFrame {
    obj: usize,
    coroutines: Coroutines<()>,
}

impl EnableAfterFrame {
    pub fn start(obj: usize) -> Self {
        let mut started = Self { obj, coroutines: Coroutines::default() };
        started.coroutines.wait(Yield::WaitForEndOfFrame, ());
        started
    }
}

impl Script for EnableAfterFrame {
    fn waits_for_the_end_of_the_frame(&self) -> bool {
        self.coroutines.wait_for_the_end_of_the_frame()
    }

    fn end_of_frame(&mut self, moment: &mut Moment) {
        for () in self.coroutines.due_at_the_end_of_the_frame() {
            moment.set_active(self.obj, true);
        }
    }
}
