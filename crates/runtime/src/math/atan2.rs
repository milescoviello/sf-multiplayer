use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use super::atan2_table::arc_tangent_of;
use super::{REST_OF_HALF_PI, exponent, first_bits};

const START_OF_PI: f64 = f64::from_bits(0x4009_21fb_5000_0000);
const REST_OF_PI: f64 = f64::from_bits(0x3e61_10b4_611a_6263);

pub fn atan2(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    arc_tangent(y.abs(), x).copysign(y)
}

fn arc_tangent(mut y: f64, mut x: f64) -> f64 {
    let is_left = x.is_sign_negative();
    let nothing = if is_left { PI } else { 0.0 };
    if y <= 0.0 {
        return nothing;
    }
    if x.abs() <= 0.0 {
        return FRAC_PI_2;
    }
    if exponent(x) < -2 && exponent(y) < -2 {
        let up = f64::from_bits(0x7fe0_0000_0000_0000);
        y *= up;
        x *= up;
    }
    match exponent(y) - exponent(x) {
        57.. => return FRAC_PI_2,
        ..-28 if !is_left => return y / x,
        ..-56 => return PI,
        _ => {}
    }
    if x.is_infinite() && y.is_infinite() {
        return if is_left { 3.0 * FRAC_PI_4 } else { FRAC_PI_4 };
    }
    let x = x.abs();
    let is_steep = x < y;
    let [mut lead, mut tail] = if is_steep { of_a_ratio(x, y) } else { of_a_ratio(y, x) };
    if is_steep {
        lead = FRAC_PI_2 - lead;
        tail = REST_OF_HALF_PI - tail;
    }
    if is_left {
        lead = START_OF_PI - lead;
        tail = REST_OF_PI - tail;
    }
    lead + tail
}

fn of_a_ratio(v: f64, u: f64) -> [f64; 2] {
    let ratio = v / u;
    if ratio > 0.0625 {
        return beside_a_known_one(v, u, ratio);
    }
    if ratio < 1e-8 {
        return [0.0, ratio];
    }
    let [start_of_u, start_of_the_ratio] = [u, ratio].map(|value| first_bits(value, 32));
    let (rest_of_u, rest_of_the_ratio) = (u - start_of_u, ratio - start_of_the_ratio);
    let missing =
        (((v - start_of_u * start_of_the_ratio) - rest_of_u * start_of_the_ratio) - u * rest_of_the_ratio) / u;
    let s = ratio * ratio;
    let series = 0.333_333_333_333_331_7
        - s * (0.199_999_999_993_932_23
            - s * (0.142_857_135_618_071_7 - s * (0.111_107_362_835_145_26 - s * 0.090_029_810_285_449_79)));
    [0.0, ratio + (missing - ratio * s * series)]
}

fn beside_a_known_one(v: f64, u: f64, ratio: f64) -> [f64; 2] {
    let index = (256.0 * ratio + 0.5) as usize;
    let [lead, tail] = arc_tangent_of(index);
    let known = index as f64 / 256.0;
    let down = f64::from_bits(((1023 - exponent(u)) as u64) << 52);
    let (u, v) = (u * down, v * down);
    let start_of_u = first_bits(u, 37);
    let rest_of_u = u - start_of_u;
    let r = ((v - known * start_of_u) - known * rest_of_u) / (u + known * v);
    let s = r * r;
    let series = s * (0.333_333_333_332_240_97 - s * 0.199_999_180_389_891_42);
    [lead, tail + r - r * series]
}
