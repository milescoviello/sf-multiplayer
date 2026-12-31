use sf_maps::Curve;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::about_an_axis;

use crate::utility::{is_zero, mathf_min, mathf_round};
use crate::{Rect, Vector2};

pub type Conversion = fn(&TouchCamera, Vec3) -> Vec3;

#[derive(Clone, Copy, Debug)]
pub struct TouchCamera {
    pub orthographic_size: f32,
    pub rect: Rect,
    pub pixel_rect: Rect,
    pub position: Vec3,
    pub screen_to_world_point: Conversion,
    pub viewport_to_world_point: Conversion,
    pub screen_to_viewport_point: Conversion,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchUnitType {
    #[default]
    Percent,
    Pixels,
}

#[derive(Clone, Debug)]
pub struct TouchView {
    pub touch_camera: Option<TouchCamera>,
    pub delta_time: f32,
    pub realtime_since_startup: f32,
    pub evaluate: fn(&Curve, f32) -> f32,
    pub angle_axis: fn(Vec3, f32) -> Quat,
    view_size: Vec3,
    screen_size: Vector2,
    half_screen_size: Vector2,
    percent_to_world: f32,
    half_percent_to_world: f32,
    pixel_to_world: f32,
    half_pixel_to_world: f32,
}

impl Default for TouchView {
    fn default() -> Self {
        Self {
            touch_camera: None,
            delta_time: 0.0,
            realtime_since_startup: 0.0,
            evaluate: sf_maps::evaluate,
            angle_axis: about_an_axis,
            view_size: Vec3::ZERO,
            screen_size: Vector2::ZERO,
            half_screen_size: Vector2::ZERO,
            percent_to_world: 0.0,
            half_percent_to_world: 0.0,
            pixel_to_world: 0.0,
            half_pixel_to_world: 0.0,
        }
    }
}

impl TouchView {
    pub fn view_size(&self) -> Vec3 {
        self.view_size
    }

    pub fn screen_size(&self) -> Vector2 {
        self.screen_size
    }

    pub fn half_screen_size(&self) -> Vector2 {
        self.half_screen_size
    }

    pub fn percent_to_world(&self) -> f32 {
        self.percent_to_world
    }

    pub fn half_percent_to_world(&self) -> f32 {
        self.half_percent_to_world
    }

    pub fn pixel_to_world(&self) -> f32 {
        self.pixel_to_world
    }

    pub fn half_pixel_to_world(&self) -> f32 {
        self.half_pixel_to_world
    }

    pub(super) fn update_screen_size(&mut self, current_screen_size: Vector2) {
        self.screen_size = current_screen_size;
        self.half_screen_size = current_screen_size.times(0.5);
        self.view_size = self.view_to_world_point(Vector2 { x: 1.0, y: 1.0 }) * 0.02;
        self.percent_to_world = mathf_min(self.view_size.x, self.view_size.y);
        self.half_percent_to_world = self.percent_to_world / 2.0;
        if let Some(camera) = &self.touch_camera {
            self.half_pixel_to_world = camera.orthographic_size / self.screen_size.y;
            self.pixel_to_world = self.half_pixel_to_world * 2.0;
        }
    }

    fn touch_camera_if_valid(&self) -> Option<&TouchCamera> {
        let is_flat = |rect: &Rect| is_zero(rect.width) && is_zero(rect.height);
        let camera = self.touch_camera.as_ref()?;
        let is_valid = !is_zero(camera.orthographic_size) && !is_flat(&camera.rect) && !is_flat(&camera.pixel_rect);
        is_valid.then_some(camera)
    }

    fn convert(&self, point: Vector2, by: fn(&TouchCamera) -> Conversion) -> Vec3 {
        let camera = self.touch_camera_if_valid();
        camera.map_or(Vec3::ZERO, |camera| by(camera)(camera, vec3(point.x, point.y, -camera.position.z)))
    }

    pub fn screen_to_world_point(&self, point: Vector2) -> Vec3 {
        self.convert(point, |camera| camera.screen_to_world_point)
    }

    pub fn view_to_world_point(&self, point: Vector2) -> Vec3 {
        self.convert(point, |camera| camera.viewport_to_world_point)
    }

    pub fn screen_to_view_point(&self, point: Vector2) -> Vec3 {
        self.convert(point, |camera| camera.screen_to_viewport_point)
    }

    pub fn convert_to_world(&self, value: f32, unit_type: TouchUnitType) -> f32 {
        match unit_type {
            TouchUnitType::Percent => value * self.percent_to_world,
            TouchUnitType::Pixels => value * self.pixel_to_world,
        }
    }

    pub fn percent_to_world_rect(&self, rect: Rect) -> Rect {
        let from_the_middle = |percent: f32, size: f32| ((f64::from(percent) - 50.0) * f64::from(size)) as f32;
        Rect {
            x: from_the_middle(rect.x, self.view_size.x),
            y: from_the_middle(rect.y, self.view_size.y),
            width: rect.width * self.view_size.x,
            height: rect.height * self.view_size.y,
        }
    }

    pub fn pixel_to_world_rect(&self, rect: Rect) -> Rect {
        let in_world = |pixels: f32| mathf_round(pixels) * self.pixel_to_world;
        Rect {
            x: in_world(rect.x - self.half_screen_size.x),
            y: in_world(rect.y - self.half_screen_size.y),
            width: in_world(rect.width),
            height: in_world(rect.height),
        }
    }

    pub fn convert_rect_to_world(&self, rect: Rect, unit_type: TouchUnitType) -> Rect {
        match unit_type {
            TouchUnitType::Percent => self.percent_to_world_rect(rect),
            TouchUnitType::Pixels => self.pixel_to_world_rect(rect),
        }
    }
}
