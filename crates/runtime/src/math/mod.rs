//! Each system has a library of its own for these, and each rounds the last digit otherwise.

mod asin;
mod atan2;
mod atan2_table;
mod round;
mod sine;

pub use asin::{acos, asin};
pub use atan2::atan2;
pub use round::round;
pub use sine::{cos, sin};

const REST_OF_HALF_PI: f64 = f64::from_bits(0x3c91_a626_3314_5c07);

fn exponent(value: f64) -> i32 {
    (value.to_bits() >> 52 & 0x7ff) as i32 - 1023
}

fn first_bits(value: f64, count: u32) -> f64 {
    f64::from_bits(value.to_bits() & !(u64::MAX >> count))
}
