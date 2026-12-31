use crate::{InputControlType, Vector2};

const EPSILON: f32 = 1e-7;

pub(crate) fn mathf_min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

pub(crate) fn mathf_max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

pub(crate) fn max(v0: f32, v1: f32) -> f32 {
    if v0 <= v1 { v1 } else { v0 }
}

pub(crate) fn move_towards(current: f32, target: f32, max_delta: f32) -> f32 {
    let way = target - current;
    if way.abs() <= max_delta { target } else { current + sign(way) * max_delta }
}

pub(crate) fn mathf_round(value: f32) -> f32 {
    sf_runtime::math::round(f64::from(value)) as f32
}

pub(crate) fn sign(value: f32) -> f32 {
    if value >= 0.0 { 1.0 } else { -1.0 }
}

pub fn move_color_towards(color0: [f32; 4], color1: [f32; 4], max_delta: f32) -> [f32; 4] {
    std::array::from_fn(|part| move_towards(color0[part], color1[part], max_delta))
}

pub fn game_object_is_culled_on_current_camera(culling_mask: i32, layer: i32) -> bool {
    culling_mask & 1_i32.wrapping_shl(layer.cast_unsigned()) == 0
}

pub(crate) fn clamp01(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * clamp01(t)
}

pub(crate) fn inverse_lerp(a: f32, b: f32, value: f32) -> f32 {
    if a.to_bits() == b.to_bits() { 0.0 } else { clamp01((value - a) / (b - a)) }
}

pub fn is_not_zero(value: f32) -> bool {
    !(-EPSILON..=EPSILON).contains(&value)
}

pub fn is_zero(value: f32) -> bool {
    !is_not_zero(value)
}

pub(crate) fn approximately(v1: f32, v2: f32) -> bool {
    (f64::from(v1) - f64::from(v2)).abs() <= f64::from(EPSILON)
}

pub(crate) fn absolute_is_over_threshold(value: f32, threshold: f32) -> bool {
    value < -threshold || value > threshold
}

fn beyond_the_dead_zone(value: f32, lower: f32, upper: f32) -> f32 {
    let (value, lower, upper) = (f64::from(value), f64::from(lower), f64::from(upper));
    let past = if value < 0.0 { value + lower } else { value - lower };
    (past / (upper - lower)) as f32
}

pub(crate) fn apply_dead_zone(value: f32, lower_dead_zone: f32, upper_dead_zone: f32) -> f32 {
    if value < 0.0 {
        if value > -lower_dead_zone {
            0.0
        } else if value < -upper_dead_zone {
            -1.0
        } else {
            beyond_the_dead_zone(value, lower_dead_zone, upper_dead_zone)
        }
    } else if value < lower_dead_zone {
        0.0
    } else if value > upper_dead_zone {
        1.0
    } else {
        beyond_the_dead_zone(value, lower_dead_zone, upper_dead_zone)
    }
}

pub(crate) fn apply_separate_dead_zone(x: f32, y: f32, lower_dead_zone: f32, upper_dead_zone: f32) -> Vector2 {
    let apply = |value| apply_dead_zone(value, lower_dead_zone, upper_dead_zone);
    Vector2 { x: apply(x), y: apply(y) }.normalized()
}

pub(crate) fn apply_circular_dead_zone(x: f32, y: f32, lower_dead_zone: f32, upper_dead_zone: f32) -> Vector2 {
    let vector = Vector2 { x, y };
    let magnitude = vector.magnitude();
    if magnitude < lower_dead_zone {
        Vector2::ZERO
    } else if magnitude > upper_dead_zone {
        vector.normalized()
    } else {
        vector.normalized().times(beyond_the_dead_zone(magnitude, lower_dead_zone, upper_dead_zone))
    }
}

pub(crate) fn apply_snapping(value: f32, threshold: f32) -> f32 {
    if value < -threshold {
        -1.0
    } else if value > threshold {
        1.0
    } else {
        0.0
    }
}

pub(crate) fn value_from_sides(negative_side: f32, positive_side: f32) -> f32 {
    let (negative, positive) = (negative_side.abs(), positive_side.abs());
    if approximately(negative, positive) {
        0.0
    } else if negative > positive {
        -negative
    } else {
        positive
    }
}

pub(crate) fn target_is_button(target: InputControlType) -> bool {
    (InputControlType::Action1..=InputControlType::Action12).contains(&target)
        || (InputControlType::Button0..=InputControlType::Button19).contains(&target)
}

pub(crate) fn target_is_standard(target: InputControlType) -> bool {
    (InputControlType::LeftStickUp..=InputControlType::Action12).contains(&target) || target_is_alias(target)
}

pub(crate) fn target_is_alias(target: InputControlType) -> bool {
    (InputControlType::Command..=InputControlType::DPadY).contains(&target)
}
