use glam::{Mat4, Vec2, Vec4};

const DEPTH: f32 = 10.0;
const NEAR: f32 = 0.3;
const FAR: f32 = 1000.0;
const NARROWEST_ASPECT: f32 = 1.78;

pub struct View {
    pub center: Vec2,
    pub zoom: f32,
    pub shaken_by: Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self { center: Vec2::ZERO, zoom: 1.0, shaken_by: Vec2::ZERO }
    }
}

impl View {
    pub fn half_height(&self, aspect: f32) -> f32 {
        aspect.max(NARROWEST_ASPECT) * 10.0 / aspect / self.zoom
    }

    pub fn clip_from_world(&self, aspect: f32) -> Mat4 {
        let half_height = self.half_height(aspect);
        let center = self.center + self.shaken_by;
        let across = 1.0 / (half_height * aspect);
        let up = 1.0 / half_height;
        let into = 1.0 / (FAR - NEAR);
        Mat4::from_cols(
            Vec4::new(0.0, 0.0, -into, 0.0),
            Vec4::new(0.0, up, 0.0, 0.0),
            Vec4::new(-across, 0.0, 0.0, 0.0),
            Vec4::new(center.x * across, -center.y * up, 1.0 - (DEPTH - NEAR) * into, 1.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::View;

    #[test]
    fn the_camera_looks_along_x_with_z_to_the_left() {
        let clip = View::default().clip_from_world(16.0 / 9.0);
        let half_height = 10.0125;
        let corner = clip.project_point3(Vec3::new(0.0, half_height, -half_height * 16.0 / 9.0));
        assert!((corner.x - 1.0).abs() < 1e-5 && (corner.y - 1.0).abs() < 1e-5);
        let (near, far) = (clip.project_point3(Vec3::ZERO).z, clip.project_point3(Vec3::X * 15.0).z);
        assert!(1.0 > near && near > far && far > 0.0);
    }
}
