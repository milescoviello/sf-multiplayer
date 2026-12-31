pub const EPSILON: f64 = 1e-12;

pub struct MathUtil;

impl MathUtil {
    pub fn are_values_equal(val1: f64, val2: f64) -> bool {
        Self::are_values_equal_within(val1, val2, EPSILON)
    }

    pub fn are_values_equal_within(val1: f64, val2: f64, tolerance: f64) -> bool {
        val1 >= val2 - tolerance && val1 <= val2 + tolerance
    }

    pub fn is_value_between(val: f64, min: f64, max: f64, tolerance: f64) -> bool {
        let (min, max) = if min > max { (max, min) } else { (min, max) };
        val + tolerance >= min && val - tolerance <= max
    }

    pub fn round_with_precision(f: f64, precision: f64) -> f64 {
        if precision < 0.0 {
            return f;
        }
        let num = 10.0_f64.powf(precision);
        (f * num).floor() / num
    }

    pub fn clamp(a: f64, low: f64, high: f64) -> f64 {
        Self::max(low, Self::min(a, high))
    }

    pub fn swap<T>(a: &mut T, b: &mut T) {
        std::mem::swap(a, b);
    }

    pub fn jenkins32_hash(data: &[u8], initial_value: u32) -> u32 {
        let mut hash = initial_value;
        for byte in data {
            hash = hash.wrapping_add(u32::from(*byte));
            hash = hash.wrapping_add(hash << 10);
            hash = hash.wrapping_add(hash >> 6);
        }
        hash = hash.wrapping_add(hash << 3);
        hash ^= hash >> 11;
        hash.wrapping_add(hash << 15)
    }

    /// The runtime of the game gives back the second one when both are equal, also of 0 and -0, and nothing sensible for
    /// what is no number.
    pub(super) fn min(val1: f64, val2: f64) -> f64 {
        if val1.is_nan() || val2.is_nan() {
            return f64::NAN;
        }
        if val1 < val2 { val1 } else { val2 }
    }

    pub(super) fn max(val1: f64, val2: f64) -> f64 {
        if val1.is_nan() || val2.is_nan() {
            return f64::NAN;
        }
        if val1 > val2 { val1 } else { val2 }
    }
}
