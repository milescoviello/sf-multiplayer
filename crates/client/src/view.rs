use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::line::CameraMatrices;

const NEAR: f32 = 0.3;
const FAR: f32 = 1000.0;
const NARROWEST_ASPECT: f32 = 1.78;
const HALF_HEIGHT: f32 = 10.0;

pub struct View {
    pub center: Vec2,
    pub zoom: f32,
    pub zoom_of_the_map: f32,
    pub shaken_by: Vec2,
    pub slid: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { center: Vec2::ZERO, zoom: 1.0, zoom_of_the_map: 1.0, shaken_by: Vec2::ZERO, slid: 0.0 }
    }
}

impl View {
    pub fn half_height(&self, aspect: f32) -> f32 {
        let [widened, own, zoom] = [aspect.max(NARROWEST_ASPECT), aspect, self.zoom_of_the_map].map(f64::from);
        (widened * f64::from(HALF_HEIGHT) / own * zoom) as f32 / self.zoom
    }

    pub fn looks_at(&self) -> Vec2 {
        self.center + self.shaken_by - Vec2::X * self.slid
    }

    pub fn eye(&self) -> Vec3 {
        let center = self.looks_at();
        Vec3::new(CAMERA_AT, center.y, -center.x)
    }

    pub fn camera_matrices(&self) -> CameraMatrices {
        camera_from_world(self.looks_at()).into()
    }

    pub fn clip_from_world(&self, aspect: f32) -> Mat4 {
        clip_from_world(self.looks_at(), self.half_height(aspect), aspect)
    }

    pub fn clip_from_menu(aspect: f32) -> Mat4 {
        clip_from_camera(HALF_HEIGHT, aspect) * pause_from_world()
    }
}

const CAMERA_AT: f32 = -10.000_001;
const TILT: f32 = 5.960_464_5e-8;

fn camera_from_world(center: Vec2) -> Mat4 {
    let (x, y, z) = (CAMERA_AT, center.y, -center.x);
    Mat4::from_cols(
        Vec4::new(TILT, 0.0, -1.0, 0.0),
        Vec4::new(0.0, 1.0, 0.0, 0.0),
        Vec4::new(-1.0, 0.0, -TILT, 0.0),
        Vec4::new(-(TILT * x - z), -y, x + TILT * z, 1.0),
    )
}

fn pause_from_world() -> Mat4 {
    const TILT: f32 = 2.980_232_2e-8;
    const PAUSE_AT: f32 = -2.28;
    Mat4::from_cols(
        Vec4::new(1.0, 0.0, TILT, 0.0),
        Vec4::new(0.0, 1.0, 0.0, 0.0),
        Vec4::new(TILT, 0.0, -1.0, 0.0),
        Vec4::new(0.0, 0.0, PAUSE_AT, 1.0),
    )
}

fn clip_from_camera(half_height: f32, aspect: f32) -> Mat4 {
    let into = 1.0 / (FAR - NEAR);
    Mat4::from_cols(
        Vec4::new(1.0 / (half_height * aspect), 0.0, 0.0, 0.0),
        Vec4::new(0.0, 1.0 / half_height, 0.0, 0.0),
        Vec4::new(0.0, 0.0, into, 0.0),
        Vec4::new(0.0, 0.0, FAR * into, 1.0),
    )
}

fn clip_from_world(center: Vec2, half_height: f32, aspect: f32) -> Mat4 {
    clip_from_camera(half_height, aspect) * camera_from_world(center)
}

pub fn depth(place: Vec3) -> f32 {
    (place.x + TILT * place.z) - CAMERA_AT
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
