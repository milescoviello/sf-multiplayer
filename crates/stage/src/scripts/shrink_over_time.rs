use sf_physics::math::Vec3;

use super::Script;
use crate::level::Moment;

#[derive(Clone)]
pub struct ShrinkOverTime {
    seconds_to_shrink: f32,
    local_scale: Vec3,
    counter: f32,
}

impl ShrinkOverTime {
    pub fn start(seconds_to_shrink: f32, moment: &Moment) -> Self {
        Self { seconds_to_shrink, local_scale: moment.local().scale, counter: 1.0 }
    }
}

impl Script for ShrinkOverTime {
    fn update(&mut self, moment: &mut Moment) {
        self.counter -= moment.seconds / self.seconds_to_shrink;
        moment.set_scale(moment.node, self.local_scale * self.counter);
        if self.counter < 0.0 {
            moment.destroy(moment.node);
        }
    }
}
