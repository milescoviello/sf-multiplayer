use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, fail};

use super::FromScript;

/// The game never charges a weapon, so its script only ever holds the bow in this shape.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BowHandler {
    pub limbs: [(usize, f32); 4],
    pub string: usize,
}

pub const STRING_BEHIND_THE_BOW: [f32; 3] = [0.0, 0.0, 0.3];

impl FromScript for BowHandler {
    const SCRIPT: &'static str = "BowHandler";

    fn from_values(values: &Record) -> Result<Self> {
        let part = |name: &str| values.part(name)?.map_or_else(|| fail(format!("a bow without {name}")), Ok);
        Ok(Self {
            limbs: [(part("top1")?, 105.0), (part("top2")?, 15.0), (part("bot1")?, -105.0), (part("bot2")?, -15.0)],
            string: part("stringPos")?,
        })
    }
}
