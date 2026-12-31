use crate::Vector2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn x_max(&self) -> f32 {
        self.width + self.x
    }

    pub fn y_max(&self) -> f32 {
        self.height + self.y
    }

    pub fn contains(&self, point: Vector2) -> bool {
        point.x >= self.x && point.x < self.x_max() && point.y >= self.y && point.y < self.y_max()
    }
}
