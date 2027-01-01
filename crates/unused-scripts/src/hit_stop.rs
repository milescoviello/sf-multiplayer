#[derive(Clone, Copy, Debug)]
pub struct HitStop {
    wait_time: f32,
}

impl HitStop {
    pub fn begin(stop: f32, realtime_since_startup: f32, time_scale: &mut f32) -> Self {
        *time_scale = 0.0;
        Self { wait_time: realtime_since_startup + stop }
    }

    pub fn move_next(self, realtime_since_startup: f32, time_scale: &mut f32) -> Option<Self> {
        if realtime_since_startup < self.wait_time {
            return Some(self);
        }
        *time_scale = 1.0;
        None
    }
}
