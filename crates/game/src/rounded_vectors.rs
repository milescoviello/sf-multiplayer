use sf_physics::math::{Vec3, vec3};
use sf_physics::script::clamp;

const FRACTOR: f64 = 100.0;

/// The runtime of the game writes a number with its first seven digits only, and rounds those to two decimals after that.
fn with_two_decimals(value: f32) -> f64 {
    const DIGITS_AFTER_THE_FIRST: usize = 6;
    let seven_digits = format!("{:.DIGITS_AFTER_THE_FIRST$e}", f64::from(value).abs());
    let (digits, exponent) = seven_digits.split_once('e').unwrap_or((&seven_digits, "0"));
    let digits: i64 = digits.replace('.', "").parse().unwrap_or_default();
    let below_the_hundredths = DIGITS_AFTER_THE_FIRST as i32 - exponent.parse::<i32>().unwrap_or_default() - 2;
    let hundredths = match u32::try_from(below_the_hundredths) {
        Ok(places) => 10_i64.checked_pow(places).map_or(0, |unit| (digits + unit / 2) / unit) as f64,
        Err(_) => digits as f64 * 10_f64.powi(-below_the_hundredths),
    };
    f64::from((hundredths / FRACTOR) as f32).copysign(value.into())
}

fn whole(value: f64) -> i32 {
    const TOO_BIG: i32 = i32::MIN;
    if value.abs() < f64::from(1_u32 << 31) { value as i32 } else { TOO_BIG }
}

fn as_short(value: f32) -> i16 {
    whole(with_two_decimals(value) * FRACTOR) as i16
}

fn as_byte(value: f32) -> i8 {
    let value = clamp(with_two_decimals(value) as f32, i8::MIN.into(), i8::MAX.into());
    whole(f64::from(value) * FRACTOR) as i8
}

fn as_big_byte(value: f32) -> i8 {
    whole(with_two_decimals(value) / FRACTOR) as i8
}

pub fn hundredths_of(value: f32) -> i8 {
    whole(with_two_decimals(value) * FRACTOR) as i8
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShortVector2 {
    pub x: i16,
    pub y: i16,
}

impl ShortVector2 {
    pub fn new([x, y]: [f32; 2]) -> Self {
        Self { x: as_short(x), y: as_short(y) }
    }

    pub fn of(own: Vec3) -> Self {
        Self::new([own.y, own.z])
    }

    pub fn to_vector3(self) -> Vec3 {
        vec3(0.0, f32::from(self.x) / 100.0, f32::from(self.y) / 100.0)
    }
}

impl std::fmt::Display for ShortVector2 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [x, y] = [self.x, self.y].map(|part| f32::from(part) / 100.0);
        write!(formatter, "({},{})  Fracotred: ({x},{y})", self.x, self.y)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ByteVector2 {
    pub x: i8,
    pub y: i8,
}

impl ByteVector2 {
    pub fn new([x, y]: [f32; 2]) -> Self {
        Self { x: as_byte(x), y: as_byte(y) }
    }

    pub fn of(own: Vec3) -> Self {
        Self::new([own.y, own.z])
    }

    pub fn with_big_numbers([x, y]: [f32; 2]) -> Self {
        Self { x: as_big_byte(x), y: as_big_byte(y) }
    }

    pub fn to_vector3(self) -> Vec3 {
        vec3(0.0, f32::from(self.x) / 100.0, f32::from(self.y) / 100.0)
    }
}
