use sf_physics::math::{Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapSpace {
    bot_left: Vec3,
    top_right: Vec3,
    middle: f32,
}

impl MapSpace {
    pub fn new(bot_left: Vec3, top_right: Vec3) -> Self {
        let [bot_left, top_right] = [bot_left, top_right].map(|corner| vec3(0.0, corner.y, corner.z));
        let middle = f64::midpoint(f64::from(bot_left.z), f64::from(top_right.z)) as f32;
        Self { bot_left, top_right, middle }
    }

    pub fn bot_left(&self) -> Vec3 {
        self.bot_left
    }

    pub fn is_on_different_sides(&self, start: Vec3, end: Vec3) -> bool {
        (start.z < self.middle) != (end.z < self.middle)
    }

    pub fn get_mirrored_position(&self, position: Vec3) -> Vec3 {
        vec3(position.x, position.y, self.middle - (position.z - self.middle))
    }

    pub fn get_distance_to_middle(&self, start: Vec3) -> f32 {
        self.middle - start.z
    }

    pub fn get_length_in_x(&self) -> f32 {
        self.top_right.z - self.bot_left.z
    }

    pub fn get_length_in_y(&self) -> f32 {
        (self.top_right.y - self.bot_left.y).abs()
    }
}
