const EPSILON: f32 = 1e-7;

pub(crate) fn mathf_min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

pub(crate) fn mathf_max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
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
