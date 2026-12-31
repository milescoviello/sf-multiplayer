use std::fmt;
use std::hash::{BuildHasher, RandomState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid(pub u128);

impl Guid {
    pub fn new_guid() -> Self {
        const VERSION_AND_VARIANT: u128 = 0xf000_c000_0000_0000_0000;
        const RANDOM: u128 = 0x4000_8000_0000_0000_0000;
        let [high, low] = [0, 1].map(|half| u128::from(RandomState::new().hash_one(half)));
        Self((high << 64 | low) & !VERSION_AND_VARIANT | RANDOM)
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let text = format!("{:032x}", self.0);
        write!(out, "{}-{}-{}-{}-{}", &text[..8], &text[8..12], &text[12..16], &text[16..20], &text[20..])
    }
}
