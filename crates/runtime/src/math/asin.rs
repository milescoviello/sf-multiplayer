use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use super::{REST_OF_HALF_PI, exponent, first_bits};

struct Reduced {
    r: f64,
    root: f64,
    u: f64,
}

fn reduced(y: f64, is_large: bool) -> Reduced {
    let r = if is_large { 0.5 * (1.0 - y) } else { y * y };
    let above = 0.227_485_835_556_935_02
        + (-0.445_017_216_867_635_6
            + (0.275_558_175_256_937_65
                + (-0.054_998_980_923_568_586 + (0.001_092_426_972_350_746_7 + 0.000_048_290_192_034_478_7 * r) * r)
                    * r)
                * r)
            * r;
    let below = 1.364_915_013_341_610_4
        + (-3.284_315_057_209_586_7
            + (2.765_688_591_572_71 + (-0.943_639_137_032_492_7 + 0.105_869_422_087_204_37 * r) * r) * r)
            * r;
    Reduced { r, root: r.sqrt(), u: r * above / below }
}

fn start_and_rest_of_the_root(own: &Reduced) -> [f64; 2] {
    let start = first_bits(own.root, 32);
    [start, (own.r - start * start) / (own.root + start)]
}

pub fn asin(x: f64) -> f64 {
    let y = x.abs();
    if exponent(x) < -28 {
        return x;
    }
    if y >= 1.0 || y.is_nan() {
        return if y > 1.0 || y.is_nan() { f64::NAN } else { FRAC_PI_2.copysign(x) };
    }
    let is_large = y >= 0.5;
    let own = reduced(y, is_large);
    let angle = if is_large {
        let [start, rest] = start_and_rest_of_the_root(&own);
        let p = 2.0 * own.root * own.u - (REST_OF_HALF_PI - 2.0 * rest);
        let q = FRAC_PI_4 - 2.0 * start;
        FRAC_PI_4 - (p - q)
    } else {
        y + y * own.u
    };
    angle.copysign(x)
}

pub fn acos(x: f64) -> f64 {
    let y = x.abs();
    if exponent(x) < -56 {
        return FRAC_PI_2;
    }
    if y >= 1.0 || y.is_nan() {
        return if y > 1.0 || y.is_nan() {
            f64::NAN
        } else if x < 0.0 {
            PI
        } else {
            0.0
        };
    }
    let is_large = y >= 0.5;
    let own = reduced(y, is_large);
    if !is_large {
        return FRAC_PI_2 - (x - (REST_OF_HALF_PI - x * own.u));
    }
    if x < 0.0 {
        return PI - 2.0 * (own.root + (own.root * own.u - REST_OF_HALF_PI));
    }
    let [start, rest] = start_and_rest_of_the_root(&own);
    2.0 * start + (2.0 * rest + 2.0 * own.root * own.u)
}
