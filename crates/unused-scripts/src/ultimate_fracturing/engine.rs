use sf_physics::math::Vec3;
use sf_physics::script::{cross, direction, dot};

pub type Vec2 = [f32; 2];
pub type Vec4 = [f32; 4];
pub type Color32 = [u8; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, toward: Vec3) -> Self {
        Self { origin, direction: direction(toward) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub distance: f32,
}

pub fn approximately(a: f32, b: f32) -> bool {
    const SHARE: f32 = 1e-6;
    const SMALLEST: f32 = f32::from_bits(8);
    (b - a).abs() < (SHARE * a.abs().max(b.abs())).max(SMALLEST)
}

impl Plane {
    pub fn at(normal: Vec3, point: Vec3) -> Self {
        let normal = direction(normal);
        Self { normal, distance: -dot(normal, point) }
    }

    pub fn through(a: Vec3, b: Vec3, c: Vec3) -> Self {
        Self::at(cross(b - a, c - a), a)
    }

    pub fn get_distance_to_point(&self, point: Vec3) -> f32 {
        (f64::from(dot(self.normal, point)) + f64::from(self.distance)) as f32
    }

    pub fn raycast(&self, ray: &Ray) -> Result<f32, f32> {
        let along = dot(ray.direction, self.normal);
        if approximately(along, 0.0) {
            return Err(0.0);
        }
        let missing = (-f64::from(dot(ray.origin, self.normal)) - f64::from(self.distance)) as f32;
        let enter = missing / along;
        if enter > 0.0 { Ok(enter) } else { Err(enter) }
    }
}
