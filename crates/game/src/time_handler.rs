use sf_physics::Scene;

#[derive(Clone, Copy, Debug)]
pub struct TimeHandler {
    pub manager_time: f32,
    pub pause_time: f32,
    pub time_scale: f32,
    rigs_are_interpolating: bool,
}

impl Default for TimeHandler {
    fn default() -> Self {
        Self { manager_time: 1.0, pause_time: 1.0, time_scale: 1.0, rigs_are_interpolating: false }
    }
}

impl TimeHandler {
    pub(crate) fn update(&mut self, scene: &mut Scene) {
        let is_one = |scale: f32| scale.to_bits() == 1.0_f32.to_bits();
        self.time_scale = if is_one(self.pause_time) { self.manager_time } else { self.pause_time };
        let is_slow = !is_one(self.time_scale);
        if is_slow && !self.rigs_are_interpolating {
            scene.smooth_every_object();
        }
        if !is_slow && self.rigs_are_interpolating {
            scene.stop_smoothing();
        }
        self.rigs_are_interpolating = is_slow;
    }
}
