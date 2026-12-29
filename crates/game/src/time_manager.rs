/// Smoothing depends on the last digits of what is left of a step, so the clock adds up the way the engine's does.
#[derive(Clone, Copy, Debug)]
pub struct TimeManager {
    pub time: f64,
    pub fixed_time: f64,
    pub unscaled_time: f64,
    fixed_unscaled_time: f64,
    fixed_delta_time: f32,
    pub(crate) fixed_unscaled_delta_time: f32,
}

impl TimeManager {
    pub(crate) fn new(fixed_delta_time: f32) -> Self {
        Self {
            time: 0.0,
            fixed_time: 0.0,
            unscaled_time: 0.0,
            fixed_unscaled_time: 0.0,
            fixed_delta_time,
            fixed_unscaled_delta_time: 0.0,
        }
    }

    pub(crate) fn pass(&mut self, seconds: f32, unscaled_seconds: f32) {
        self.time += f64::from(seconds);
        self.unscaled_time += f64::from(unscaled_seconds);
    }

    pub(crate) fn step_fixed_time(&mut self, time_scale: f32) -> bool {
        let next = self.fixed_time + f64::from(self.fixed_delta_time);
        let is_due = next <= self.time;
        if is_due {
            self.fixed_time = next;
            self.step_fixed_unscaled_time(time_scale);
        }
        is_due
    }

    fn step_fixed_unscaled_time(&mut self, time_scale: f32) {
        if time_scale != 0.0 {
            let next = (self.fixed_time - self.time) / f64::from(time_scale) + self.unscaled_time;
            self.fixed_unscaled_delta_time = (next - self.fixed_unscaled_time) as f32;
            self.fixed_unscaled_time = next;
        }
    }

    pub fn share_of_a_step(&self) -> f32 {
        ((self.time - self.fixed_time) / f64::from(self.fixed_delta_time)) as f32
    }
}
