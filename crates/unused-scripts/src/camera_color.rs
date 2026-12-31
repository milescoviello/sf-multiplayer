use sf_physics::script::lerp;

#[derive(Clone, Debug)]
pub struct CameraColor {
    pub current_color: usize,
    pub colors: Vec<[f32; 4]>,
}

impl CameraColor {
    pub fn update(&self, background_color: [f32; 4], delta_time: f32) -> [f32; 4] {
        const PER_SECOND: f32 = 5.0;
        let wanted = self.colors[self.current_color];
        std::array::from_fn(|part| lerp(background_color[part], wanted[part], delta_time * PER_SECOND))
    }
}
