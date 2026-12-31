mod gizmos;
mod pointers;
#[cfg(test)]
mod tests;
mod touch;
mod touch_button_control;
mod touch_control;
mod touch_manager;
mod touch_pool;
mod touch_sprite;
mod touch_stick_control;
mod touch_swipe_control;
mod touch_track_control;
mod touch_utility;
mod touch_view;

use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{dot, length};

pub use gizmos::{GizmoShape, Gizmos};
pub use pointers::{MousePointer, Pointers, ScreenTouch};
pub use touch::{Touch, TouchPhase, TouchType};
pub use touch_button_control::TouchButtonControl;
pub use touch_control::{AnalogTarget, ButtonTarget, Place, SnapAngles, TouchControl, TouchControlKind};
pub use touch_manager::{GizmoShowOption, TouchManager};
pub use touch_pool::{TouchPool, TouchReference};
pub use touch_sprite::{Sprite, SpriteObject, TouchSprite, TouchSpriteShape};
pub use touch_stick_control::{DragAxis, LockAxis, TouchStickControl};
pub use touch_swipe_control::TouchSwipeControl;
pub use touch_track_control::TouchTrackControl;
pub use touch_utility::{TouchControlAnchor, anchor_to_view_point, round_vector};
pub use touch_view::{Conversion, TouchCamera, TouchUnitType, TouchView};

use crate::Vector2;

pub type Color = [f32; 4];

const NEARLY_THE_SAME: f32 = 9.999_999_4e-11;
const YELLOW: Color = [1.0, 47.0 / 51.0, 0.015_686_275, 1.0];
const RED: Color = [1.0, 0.0, 0.0, 1.0];
const GREEN: Color = [0.0, 1.0, 0.0, 1.0];

impl From<Vector2> for Vec3 {
    fn from(Vector2 { x, y }: Vector2) -> Self {
        vec3(x, y, 0.0)
    }
}

impl From<Vec3> for Vector2 {
    fn from(Vec3 { x, y, .. }: Vec3) -> Self {
        Self { x, y }
    }
}

fn are_the_same(a: Vec3, b: Vec3) -> bool {
    dot(a - b, a - b) < NEARLY_THE_SAME
}

fn colors_are_the_same(a: Color, b: Color) -> bool {
    let squares = std::array::from_fn::<f64, 4, _>(|part| f64::from(a[part] - b[part]).powi(2));
    (squares.iter().sum::<f64>() as f32) < NEARLY_THE_SAME
}

fn move_towards(current: Vec3, target: Vec3, max_distance_delta: f32) -> Vec3 {
    let way = target - current;
    let distance = length(way);
    if distance <= max_distance_delta || distance == 0.0 {
        return target;
    }
    current + way.map(|part| part / distance) * max_distance_delta
}

fn change<T: Copy>(field: &mut T, value: T, is_the_same: impl FnOnce(T, T) -> bool, dirty: &mut bool) {
    if !is_the_same(*field, value) {
        *field = value;
        *dirty = true;
    }
}
