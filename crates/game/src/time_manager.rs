/// Smoothing depends on the last digits of what is left of a step, so the clock adds up the way the engine's does.
#[derive(Clone, Copy, Debug)]
pub struct TimeManager {
    pub time: f64,
    pub fixed_time: f64,
    fixed_delta_time: f32,
}

impl TimeManager {
    pub(crate) fn new(fixed_delta_time: f32) -> Self {
        Self { time: 0.0, fixed_time: 0.0, fixed_delta_time }
    }

    pub(crate) fn pass(&mut self, seconds: f32) {
        self.time += f64::from(seconds);
    }

    pub(crate) fn step_fixed_time(&mut self) -> bool {
        let next = self.fixed_time + f64::from(self.fixed_delta_time);
        let is_due = next <= self.time;
        if is_due {
            self.fixed_time = next;
        }
        is_due
    }

    pub fn share_of_a_step(&self) -> f32 {
        ((self.time - self.fixed_time) / f64::from(self.fixed_delta_time)) as f32
    }
}
