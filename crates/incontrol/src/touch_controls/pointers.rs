use crate::{TouchPhase, Vector2};

#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenTouch {
    pub finger_id: i32,
    pub phase: TouchPhase,
    pub tap_count: i32,
    pub position: Vector2,
    pub altitude_angle: f32,
    pub azimuth_angle: f32,
    pub maximum_possible_pressure: f32,
    pub pressure: f32,
    pub radius: f32,
    pub radius_variance: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MousePointer {
    pub position: Vector2,
    pub button_went_down: bool,
    pub button_went_up: bool,
    pub button_is_down: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Pointers {
    pub touches: Vec<ScreenTouch>,
    pub mouse: MousePointer,
}
