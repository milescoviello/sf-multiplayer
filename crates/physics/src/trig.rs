//! One in a thousand of the engine's own sines is not the nearest float, so a better function gives other bits.

use std::f64::consts::{FRAC_2_PI, FRAC_PI_2, FRAC_PI_4, PI};

const SINE: [f64; 4] = [-1.0 / 6.0, 1.0 / 120.0, -1.0 / 5040.0, f64::from_bits(0x3ec7_1de3_a556_c734)];
const COSINE: [f64; 4] =
    [1.0 / 24.0, f64::from_bits(0xbf56_c16c_16c1_6c16), f64::from_bits(0x3efa_01a0_1a01_a019), -1.0 / 3_628_800.0];
const COSINES_SINE: [f64; 4] = [
    -1.0 / 6.0,
    f64::from_bits(0x3f81_1111_1111_0bb3),
    f64::from_bits(0xbf2a_01a0_19e8_3e5c),
    f64::from_bits(0x3ec7_1de3_796c_de01),
];
const COSINES_COSINE: [f64; 4] = [
    1.0 / 24.0,
    f64::from_bits(0xbf56_c16c_16c1_6967),
    f64::from_bits(0x3efa_01a0_19f4_ec90),
    f64::from_bits(0xbe92_7e4f_a17f_65f6),
];

fn exponent(x: f64) -> i64 {
    ((x.to_bits() >> 52) & 0x7ff).cast_signed()
}

fn quarter_turns(x: f64) -> (i64, f64) {
    const QUARTER: f64 = f64::from_bits(0x3ff9_21fb_5440_0000);
    const REST: f64 = f64::from_bits(0x3dd0_b461_1a62_6331);
    const REST_HEAD: f64 = f64::from_bits(0x3dd0_b461_1a60_0000);
    const REST_TAIL: f64 = f64::from_bits(0x3ba3_198a_2e03_7073);
    let turns = (x * FRAC_2_PI + 0.5).trunc();
    let left = x - turns * QUARTER;
    let within = left - turns * REST;
    if exponent(x) - exponent(within) <= 15 {
        return (turns as i64, within);
    }
    let closer = left - turns * REST_HEAD;
    let lost = turns * REST_TAIL - ((left - closer) - turns * REST_HEAD);
    (turns as i64, closer - lost)
}

fn series([a, b, c, d]: [f64; 4], squared: f64) -> f64 {
    (d * squared + c) * (squared * squared) + (b * squared + a)
}

fn sine_series(x: f64, terms: [f64; 4]) -> f64 {
    let squared = x * x;
    series(terms, squared) * (x * squared) + x
}

fn cosine_series(x: f64, terms: [f64; 4]) -> f64 {
    let squared = x * x;
    series(terms, squared) * (squared * squared) + (1.0 - 0.5 * squared)
}

fn reduced_sine(x: f64, terms: [f64; 4]) -> f64 {
    match exponent(x) {
        0x3f2.. => sine_series(x, terms),
        0x3df.. => x - x * (1.0 / 6.0) * (x * x),
        _ => x,
    }
}

fn reduced_cosine(x: f64, terms: [f64; 4]) -> f64 {
    match exponent(x) {
        0x3f2.. => cosine_series(x, terms),
        0x3df.. => 1.0 - x * x * 0.5,
        _ => 1.0,
    }
}

pub fn sine(radians: f32) -> f32 {
    let x = f64::from(radians);
    if x.abs() <= FRAC_PI_4 {
        let found = match exponent(x) {
            0x3f8.. => sine_series(x, SINE),
            0x3f2.. => x - x * x * x * (1.0 / 6.0),
            _ => x,
        };
        return found as f32;
    }
    let (turns, within) = quarter_turns(x.abs());
    let found = if turns & 1 == 0 { reduced_sine(within, SINE) } else { reduced_cosine(within, COSINE) };
    (if (turns & 2 != 0) == (x < 0.0) { found } else { -found }) as f32
}

pub fn cosine(radians: f32) -> f32 {
    let x = f64::from(radians).abs();
    if x <= FRAC_PI_4 {
        return cosine_series(x, COSINES_COSINE) as f32;
    }
    let (turns, within) = quarter_turns(x);
    let found =
        if turns & 1 == 0 { reduced_cosine(within, COSINES_COSINE) } else { reduced_sine(within, COSINES_SINE) };
    (if (turns + 1) & 2 == 0 { found } else { -found }) as f32
}

pub fn tangent(radians: f32) -> f32 {
    const ABOVE: [f64; 2] = [f64::from_bits(0x3fd8_a8b0_da56_cb17), f64::from_bits(0x3f91_9dba_6efd_6aad)];
    const BELOW: [f64; 3] = [
        f64::from_bits(0x3ff2_7e84_a3e7_3a2e),
        f64::from_bits(0x3fe0_7266_d7b3_511b),
        f64::from_bits(0x3f92_e290_03c6_92d9),
    ];
    let x = f64::from(radians);
    let (turns, within) = if x.abs() <= FRAC_PI_4 { (0, x.abs()) } else { quarter_turns(x.abs()) };
    let squared = within * within;
    let found = if turns == 0 && exponent(within) < 0x3f8 {
        if exponent(within) < 0x3f2 { within } else { squared * within * (1.0 / 3.0) + within }
    } else {
        let above = (ABOVE[0] - squared * ABOVE[1]) * (within * squared);
        above / ((squared * BELOW[2] - BELOW[1]) * squared + BELOW[0]) + within
    };
    let found = if turns & 1 == 0 { found } else { -1.0 / found };
    (if x < 0.0 { -found } else { found }) as f32
}

fn arc_fraction(squared: f32) -> f32 {
    let above =
        (((-0.013_381_929 - squared * 0.003_961_374_5) * squared - 0.056_529_87) * squared + 0.184_161_6) * squared;
    above / (1.104_969_6 - squared * 0.836_411_3)
}

fn head(value: f32) -> f32 {
    f32::from_bits(value.to_bits() & 0xffff_0000)
}

pub fn arc_sine(share: f32) -> f32 {
    const SMALLEST: f32 = 1.0 / 16_384.0;
    const EIGHTH_OF_A_TURN: f32 = f32::from_bits(0x3f49_0fda);
    const REST_OF_A_QUARTER: f32 = f32::from_bits(0x33a2_2168);
    let y = share.abs();
    if y < SMALLEST {
        return share;
    }
    let found = if y >= 1.0 {
        std::f32::consts::FRAC_PI_2
    } else if y < 0.5 {
        arc_fraction(y * y) * y + y
    } else {
        let squared = (1.0 - y) * 0.5;
        let root = squared.sqrt();
        let cut = head(root);
        let lost = (squared - cut * cut) / (cut + root);
        let part = root * 2.0 * arc_fraction(squared) - (REST_OF_A_QUARTER - lost * 2.0);
        EIGHTH_OF_A_TURN - (part - (EIGHTH_OF_A_TURN - cut * 2.0))
    };
    found.copysign(share)
}

pub fn arc_cosine(share: f32) -> f32 {
    const SMALLEST: f32 = 1.0 / 67_108_864.0;
    const LOST: f64 = f64::from_bits(0x3c91_a626_3314_5c07);
    let y = share.abs();
    if y < SMALLEST {
        return std::f32::consts::FRAC_PI_2;
    }
    if y >= 1.0 {
        return if share > 0.0 { 0.0 } else { std::f32::consts::PI };
    }
    if y < 0.5 {
        let part = f64::from(arc_fraction(y * y) * share);
        return (FRAC_PI_2 - (f64::from(share) - (LOST - part))) as f32;
    }
    let squared = (1.0 - y) * 0.5;
    let root = squared.sqrt();
    let fraction = arc_fraction(squared);
    if share < 0.0 {
        return (PI - ((f64::from(fraction * root) - LOST) + f64::from(root)) * 2.0) as f32;
    }
    let cut = head(root);
    ((squared - cut * cut) / (cut + root)) * 2.0 + root * 2.0 * fraction + cut * 2.0
}

#[cfg(test)]
mod tests {
    use super::arc_cosine;

    #[test]
    fn some_arc_cosines_are_one_bit_beside_the_nearest_float() {
        for (share, found) in [(0x3f09_374c, 0x3f80_a744), (0x3f16_2d0e, 0x3f71_a42a), (0x3f2a_9fbe, 0x3f57_5eee)] {
            assert_eq!(arc_cosine(f32::from_bits(share)).to_bits(), found);
        }
    }
}
