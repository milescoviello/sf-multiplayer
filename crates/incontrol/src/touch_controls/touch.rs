use sf_physics::script::clamp;

use crate::Vector2;
use crate::touch_controls::pointers::{Pointers, ScreenTouch};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchPhase {
    Began,
    Moved,
    Stationary,
    #[default]
    Ended,
    Canceled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchType {
    #[default]
    Direct,
    Indirect,
    Stylus,
    Mouse,
}

#[derive(Clone, Debug)]
pub struct Touch {
    pub finger_id: i32,
    pub phase: TouchPhase,
    pub tap_count: i32,
    pub position: Vector2,
    pub delta_position: Vector2,
    pub last_position: Vector2,
    pub delta_time: f32,
    pub update_tick: u64,
    pub touch_type: TouchType,
    pub altitude_angle: f32,
    pub azimuth_angle: f32,
    pub maximum_possible_pressure: f32,
    pub pressure: f32,
    pub radius: f32,
    pub radius_variance: f32,
}

impl Default for Touch {
    fn default() -> Self {
        Self {
            finger_id: Self::FINGER_ID_NONE,
            phase: TouchPhase::Ended,
            tap_count: 0,
            position: Vector2::ZERO,
            delta_position: Vector2::ZERO,
            last_position: Vector2::ZERO,
            delta_time: 0.0,
            update_tick: 0,
            touch_type: TouchType::Direct,
            altitude_angle: 0.0,
            azimuth_angle: 0.0,
            maximum_possible_pressure: 0.0,
            pressure: 0.0,
            radius: 0.0,
            radius_variance: 0.0,
        }
    }
}

impl Touch {
    pub const FINGER_ID_NONE: i32 = -1;
    pub const FINGER_ID_MOUSE: i32 = -2;

    pub fn normalized_pressure(&self) -> f32 {
        clamp(self.pressure / self.maximum_possible_pressure, 0.001, 1.0)
    }

    pub(super) fn reset(&mut self) {
        *self = Self { maximum_possible_pressure: 1.0, ..Self::default() };
    }

    fn begin_at(&mut self, position: Vector2) {
        self.delta_position = Vector2::ZERO;
        self.last_position = position;
        self.position = position;
    }

    fn move_to(&mut self, position: Vector2) {
        self.delta_position = position.minus(self.last_position);
        self.last_position = self.position;
        self.position = position;
    }

    pub(super) fn set_with_touch_data(
        &mut self,
        touch: &ScreenTouch,
        screen_width: f32,
        update_tick: u64,
        delta_time: f32,
    ) {
        self.phase = touch.phase;
        self.tap_count = touch.tap_count;
        self.altitude_angle = touch.altitude_angle;
        self.azimuth_angle = touch.azimuth_angle;
        self.maximum_possible_pressure = touch.maximum_possible_pressure;
        self.pressure = touch.pressure;
        self.radius = touch.radius;
        self.radius_variance = touch.radius_variance;
        let mut position = touch.position;
        if position.x < 0.0 {
            position.x += screen_width;
        }
        if self.phase == TouchPhase::Began {
            self.begin_at(position);
        } else {
            if self.phase == TouchPhase::Stationary {
                self.phase = TouchPhase::Moved;
            }
            self.move_to(position);
        }
        self.delta_time = delta_time;
        self.update_tick = update_tick;
    }

    pub(super) fn set_with_mouse_data(&mut self, pointers: &Pointers, update_tick: u64, delta_time: f32) -> bool {
        let mouse = &pointers.mouse;
        let phase = if !pointers.touches.is_empty() {
            return false;
        } else if mouse.button_went_down {
            TouchPhase::Began
        } else if mouse.button_went_up {
            TouchPhase::Ended
        } else if mouse.button_is_down {
            TouchPhase::Moved
        } else {
            return false;
        };
        let position = mouse.position.rounded();
        self.phase = phase;
        self.pressure = if phase == TouchPhase::Ended { 0.0 } else { 1.0 };
        self.maximum_possible_pressure = 1.0;
        self.tap_count = 1;
        self.touch_type = TouchType::Mouse;
        if phase == TouchPhase::Began {
            self.begin_at(position);
        } else {
            self.move_to(position);
        }
        self.delta_time = delta_time;
        self.update_tick = update_tick;
        true
    }
}
