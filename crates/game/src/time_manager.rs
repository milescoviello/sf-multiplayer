pub fn ticks_of_the_clock() -> i64 {
    const TICKS_BEFORE_1970: i64 = 621_355_968_000_000_000;
    const NANOSECONDS_A_TICK: u128 = 100;
    let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    TICKS_BEFORE_1970 + (since_1970.as_nanos() / NANOSECONDS_A_TICK) as i64
}

/// Smoothing depends on the last digits of what is left of a step, so the clock adds up the way the engine's does.
#[derive(Clone, Copy, Debug)]
pub struct TimeManager {
    pub time: f64,
    pub fixed_time: f64,
    pub unscaled_time: f64,
    fixed_unscaled_time: f64,
    fixed_delta_time: f32,
    has_stepped: bool,
    pub(crate) fixed_unscaled_delta_time: f32,
}

impl TimeManager {
    pub fn new(fixed_delta_time: f32) -> Self {
        Self {
            time: 0.0,
            fixed_time: 0.0,
            unscaled_time: 0.0,
            fixed_unscaled_time: 0.0,
            fixed_delta_time,
            has_stepped: false,
            fixed_unscaled_delta_time: 0.0,
        }
    }

    #[must_use]
    pub fn at(self, [time, fixed_time]: [f64; 2]) -> Self {
        Self { time, fixed_time, has_stepped: true, ..self }
    }

    pub fn pass(&mut self, seconds: f32, unscaled_seconds: f32) {
        self.time += f64::from(seconds);
        self.unscaled_time += f64::from(unscaled_seconds);
    }

    /// The first frame takes one step before any time has passed.
    pub fn step_fixed_time(&mut self, time_scale: f32) -> bool {
        if !std::mem::replace(&mut self.has_stepped, true) {
            return true;
        }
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

#[cfg(test)]
mod tests {
    use super::TimeManager;

    #[test]
    fn the_first_frame_takes_a_step_before_any_time_has_passed() {
        let mut clock = TimeManager::new(0.02);
        assert_eq!([(); 2].map(|()| clock.step_fixed_time(1.0)), [true, false]);
        assert_eq!(clock.fixed_time.to_bits(), 0);
        clock.pass(0.02, 0.02);
        assert_eq!([(); 2].map(|()| clock.step_fixed_time(1.0)), [true, false]);
    }
}
