use std::path::Path;

use crate::{InputControlType, Vector2};

const EPSILON: f32 = 1e-7;

pub(crate) fn mathf_min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

pub(crate) fn mathf_max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

pub fn max(v0: f32, v1: f32) -> f32 {
    if v0 <= v1 { v1 } else { v0 }
}

pub fn min(v0: f32, v1: f32) -> f32 {
    if v0 >= v1 { v1 } else { v0 }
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
    let [a, b, t] = [a, b, clamp01(t)].map(f64::from);
    (a + (b - a) * t) as f32
}

pub(crate) fn inverse_lerp(a: f32, b: f32, value: f32) -> f32 {
    let [from, to, value] = [a, b, value].map(f64::from);
    if a.to_bits() == b.to_bits() { 0.0 } else { clamp01(((value - from) / (to - from)) as f32) }
}

pub fn is_not_zero(value: f32) -> bool {
    value.abs() > EPSILON
}

pub fn is_zero(value: f32) -> bool {
    value.abs() <= EPSILON
}

pub(crate) fn approximately(v1: f32, v2: f32) -> bool {
    (f64::from(v1) - f64::from(v2)).abs() <= f64::from(EPSILON)
}

pub fn vectors_are_approximately_the_same(v1: Vector2, v2: Vector2) -> bool {
    approximately(v1.x, v2.x) && approximately(v1.y, v2.y)
}

pub fn apply_smoothing(this_value: f32, last_value: f32, delta_time: f32, sensitivity: f32) -> f32 {
    if approximately(sensitivity, 1.0) {
        return this_value;
    }
    let max_delta = (f64::from(delta_time) * f64::from(sensitivity) * 100.0) as f32;
    let turns_around = is_not_zero(this_value) && sign(last_value) * sign(this_value) < 0.0;
    move_towards(if turns_around { 0.0 } else { last_value }, this_value, max_delta)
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

pub fn next_power_of_two(value: i32) -> i32 {
    if value <= 0 {
        return 0;
    }
    let mut value = value - 1;
    for shift in [1, 2, 4, 8, 16] {
        value |= value >> shift;
    }
    value.wrapping_add(1)
}

pub fn array_resize<T: Clone + Default>(array: &mut Vec<T>, capacity: usize) {
    if capacity > array.len() {
        array.resize(next_power_of_two(capacity as i32) as usize, T::default());
    }
}

pub fn array_expand<T: Clone + Default>(array: &mut Vec<T>, capacity: usize) {
    if capacity > array.len() {
        *array = vec![T::default(); next_power_of_two(capacity as i32) as usize];
    }
}

pub const fn plugin_file_extension() -> &'static str {
    ".dll"
}

pub const fn is_32_bit() -> bool {
    size_of::<usize>() == 4
}

pub const fn is_64_bit() -> bool {
    size_of::<usize>() == 8
}

pub fn read_from_file(path: impl AsRef<Path>) -> std::io::Result<String> {
    const MARK_OF_UTF_8: &[u8] = &[0xef, 0xbb, 0xbf];
    let bytes = std::fs::read(path)?;
    let words = |bytes: &[u8], word: fn([u8; 2]) -> u16| {
        let words: Vec<u16> = bytes.as_chunks().0.iter().map(|pair| word(*pair)).collect();
        String::from_utf16_lossy(&words)
    };
    Ok(match bytes.as_slice() {
        [0xff, 0xfe, rest @ ..] => words(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => words(rest, u16::from_be_bytes),
        all => String::from_utf8_lossy(all.strip_prefix(MARK_OF_UTF_8).unwrap_or(all)).into_owned(),
    })
}

pub fn write_to_file(path: impl AsRef<Path>, data: &str) -> std::io::Result<()> {
    std::fs::write(path, data)
}
