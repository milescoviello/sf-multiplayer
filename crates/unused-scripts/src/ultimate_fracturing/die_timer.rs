#[derive(Clone, Copy, Debug)]
pub struct DieTimer {
    pub seconds_to_die: f32,
    pub offscreen_life_time: f32,
    timer: f32,
}

impl Default for DieTimer {
    fn default() -> Self {
        Self { seconds_to_die: f32::INFINITY, offscreen_life_time: f32::INFINITY, timer: 0.0 }
    }
}

impl DieTimer {
    pub fn start(&mut self) {
        self.timer = 0.0;
    }

    pub fn update(&mut self, delta_time: f32) -> bool {
        self.timer += delta_time;
        self.timer > self.seconds_to_die
    }
}
