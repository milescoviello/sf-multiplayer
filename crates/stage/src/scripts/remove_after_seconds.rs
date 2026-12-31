use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct RemoveAfterSeconds {
    pub time: f32,
}

impl Script for RemoveAfterSeconds {
    fn update(&mut self, moment: &mut Moment) {
        self.time -= moment.seconds;
        if self.time < 0.0 {
            moment.destroy(moment.node);
        }
    }
}
