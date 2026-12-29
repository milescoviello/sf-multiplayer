#[derive(Clone, Copy, Debug)]
pub struct TimeHandler {
    pub manager_time: f32,
    pub pause_time: f32,
    pub time_scale: f32,
}

impl Default for TimeHandler {
    fn default() -> Self {
        Self { manager_time: 1.0, pause_time: 1.0, time_scale: 1.0 }
    }
}

impl TimeHandler {
    pub(crate) fn update(&mut self) {
        let is_running = self.pause_time.to_bits() == 1.0_f32.to_bits();
        self.time_scale = if is_running { self.manager_time } else { self.pause_time };
    }
}
