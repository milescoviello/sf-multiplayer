use sf_physics::math::Vec3;

use super::Script;
use crate::moment::Moment;

#[derive(Clone, Copy, Debug)]
pub struct ShrinkOverTime {
    seconds_to_shrink: f32,
    local_scale: Option<Vec3>,
    counter: f32,
    scale_before: Option<Vec3>,
}

impl ShrinkOverTime {
    pub fn new(seconds_to_shrink: f32) -> Self {
        Self { seconds_to_shrink, local_scale: None, counter: 1.0, scale_before: None }
    }

    /// The engine starts a script that is added in a coroutine before the frame ends, and what swells or shrinks by another
    /// script gets its next size only after that.
    #[must_use]
    pub fn started_at(self, scale: Vec3) -> Self {
        Self { local_scale: Some(scale), ..self }
    }

    pub fn shrink(&mut self, scale: Vec3, seconds: f32) -> Vec3 {
        self.scale_before = Some(scale);
        let local_scale = *self.local_scale.get_or_insert(scale);
        let share = f64::from(seconds) / f64::from(self.seconds_to_shrink);
        self.counter = (f64::from(self.counter) - share) as f32;
        local_scale * self.counter
    }

    /// The engine updates a script that was added later after the one that lays a line, so a line is a frame behind.
    pub fn scale_before(&self) -> Option<Vec3> {
        self.scale_before
    }

    pub fn is_gone(&self) -> bool {
        self.counter < 0.0
    }
}

impl Default for ShrinkOverTime {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl Script for ShrinkOverTime {
    fn update(&mut self, moment: &mut Moment) {
        let scale = self.shrink(moment.local().scale, moment.seconds);
        moment.set_scale(moment.node, scale);
        if self.is_gone() {
            moment.destroy(moment.node);
        }
    }
}
