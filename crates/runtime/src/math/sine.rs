/// The runtime leaves sine and cosine to the processor, which knows only 66 bits of pi and rounds to 64 bits before the
/// result is rounded to 53.
const HALF_PI: i128 = 0x3_243f_6a88_85a3_08d3;
const UNITS: i32 = 65;
const MOST_THAT_FITS: i32 = 56;
const FINER: f64 = 2048.0;

#[derive(Clone, Copy)]
struct Double(f64, f64);

fn sum(a: f64, b: f64) -> Double {
    let whole = a + b;
    let own = whole - a;
    Double(whole, (a - (whole - own)) + (b - own))
}

fn product(a: f64, b: f64) -> Double {
    let split = |value: f64| {
        let shifted = 134_217_729.0 * value;
        let high = shifted - (shifted - value);
        (high, value - high)
    };
    let ((a_high, a_low), (b_high, b_low)) = (split(a), split(b));
    let whole = a * b;
    Double(whole, ((a_high * b_high - whole) + a_high * b_low + a_low * b_high) + a_low * b_low)
}

impl Double {
    fn times(self, other: Self) -> Self {
        let Self(whole, rest) = product(self.0, other.0);
        let rest = rest + (self.0 * other.1 + self.1 * other.0);
        sum(whole, rest)
    }

    fn over(self, divisor: f64) -> Self {
        let whole = self.0 / divisor;
        let Self(back, lost) = product(whole, divisor);
        sum(whole, ((self.0 - back) - lost + self.1) / divisor)
    }

    fn taken_from_one(self) -> Self {
        let Self(whole, rest) = sum(1.0, -self.0);
        sum(whole, rest - self.1)
    }

    fn rounded_twice(self) -> f64 {
        let Self(whole, rest) = sum(self.0, self.1);
        let is_below = (rest < 0.0) == (whole > 0.0) && whole.to_bits().trailing_zeros() >= 52;
        let exponent = super::exponent(whole) - i32::from(is_below);
        let place = f64::from_bits(((1023 + exponent - 52) as u64) << 52) / FINER;
        whole + (rest / place).round_ties_even() * place
    }
}

fn series(square: Double, first: u32) -> Double {
    let mut own = Double(1.0, 0.0);
    for step in (0..13).rev().map(|index| first + 2 * index) {
        let divisor = f64::from(step * (step + 1));
        own = own.times(square).over(divisor).taken_from_one();
    }
    own
}

fn without_quarter_turns(x: f64) -> (Double, i128) {
    if x < std::f64::consts::FRAC_PI_4 {
        return (Double(x, 0.0), 0);
    }
    let bits = x.to_bits();
    let mantissa = i128::from(bits & ((1 << 52) - 1) | 1 << 52);
    let mut units = mantissa;
    let mut missing = super::exponent(x) - 52 + UNITS;
    while missing > 0 {
        let step = missing.min(MOST_THAT_FITS);
        units = (units << step) % (4 * HALF_PI);
        missing -= step;
    }
    let turns = (units + HALF_PI / 2) / HALF_PI;
    let rest = units - turns * HALF_PI;
    let whole = rest as f64;
    let unit = f64::from_bits(((1023 - UNITS) as u64) << 52);
    (Double(whole * unit, (rest - whole as i128) as f64 * unit), turns)
}

fn quarter(rest: Double, turns: i128) -> f64 {
    let square = rest.times(rest);
    let own = if turns % 2 == 0 { rest.times(series(square, 2)) } else { series(square, 1) };
    let value = own.rounded_twice();
    if turns % 4 < 2 { value } else { -value }
}

const TOO_FAR: f64 = 9_223_372_036_854_775_808.0;

pub fn sin(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    if x.abs() >= TOO_FAR || x.abs() < 1e-150 {
        return x;
    }
    let (rest, turns) = without_quarter_turns(x.abs());
    let value = quarter(rest, turns);
    if x < 0.0 { -value } else { value }
}

pub fn cos(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    if x.abs() >= TOO_FAR {
        return x;
    }
    let (rest, turns) = without_quarter_turns(x.abs());
    quarter(rest, turns + 1)
}
