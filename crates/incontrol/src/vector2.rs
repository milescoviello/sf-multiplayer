use crate::utility::{is_zero, mathf_round};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}

impl Vector2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub fn magnitude(self) -> f32 {
        f64::from(self.sqr_magnitude() as f32).sqrt() as f32
    }

    pub(crate) fn sqr_magnitude(self) -> f64 {
        let (x, y) = (f64::from(self.x), f64::from(self.y));
        x * x + y * y
    }

    #[must_use]
    pub fn normalized(self) -> Self {
        let magnitude = self.magnitude();
        if magnitude > 1e-5 { Self { x: self.x / magnitude, y: self.y / magnitude } } else { Self::ZERO }
    }

    pub(crate) fn plus(self, other: Self) -> Self {
        Self { x: self.x + other.x, y: self.y + other.y }
    }

    pub(crate) fn minus(self, other: Self) -> Self {
        Self { x: self.x - other.x, y: self.y - other.y }
    }

    pub(crate) fn scaled(self, other: Self) -> Self {
        Self { x: self.x * other.x, y: self.y * other.y }
    }

    pub(crate) fn rounded(self) -> Self {
        Self { x: mathf_round(self.x), y: mathf_round(self.y) }
    }

    pub(crate) fn times(self, factor: f32) -> Self {
        Self { x: self.x * factor, y: self.y * factor }
    }

    pub(crate) fn is_the_same_as(self, other: Self) -> bool {
        self.minus(other).sqr_magnitude() < f64::from(9.999_999_4e-11_f32)
    }

    pub fn angle(self) -> f32 {
        if is_zero(self.x) && is_zero(self.y) {
            return 0.0;
        }
        let mut angle = f64::from(self.x).atan2(f64::from(self.y)) as f32 * 57.295_78;
        while angle < 0.0 {
            angle += 360.0;
        }
        while angle > 360.0 {
            angle -= 360.0;
        }
        angle
    }
}
