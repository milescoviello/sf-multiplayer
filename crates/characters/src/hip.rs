use sf_physics::script::lerp;

#[derive(Clone, Copy, Debug)]
pub struct Hip {
    pub camera_importance: f32,
}

impl Default for Hip {
    fn default() -> Self {
        Self { camera_importance: 1.0 }
    }
}

impl Hip {
    pub fn update(&mut self, is_dead: bool, seconds: f32) {
        const PER_SECOND: f32 = 2.0;
        self.camera_importance = lerp(self.camera_importance, if is_dead { 0.0 } else { 1.0 }, seconds * PER_SECOND);
    }
}
