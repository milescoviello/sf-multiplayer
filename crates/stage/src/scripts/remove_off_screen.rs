use super::Script;
use crate::moment::Moment;

#[derive(Clone, Default)]
pub struct RemoveOffScreen {
    counter: f32,
}

impl Script for RemoveOffScreen {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
        let at = moment.position(moment.node);
        if self.counter >= 3.0 && (at.z.abs() > 19.0 || at.y < -11.5) {
            moment.destroy(moment.node);
        }
    }
}
