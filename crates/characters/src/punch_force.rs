use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PunchForce {
    pub damage_multiplier: f32,
    pub force_multiplier: f32,
    pub unblockable: bool,
}

impl FromScript for PunchForce {
    const SCRIPT: &'static str = "PunchForce";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            damage_multiplier: values.number("damageMultiplier")?,
            force_multiplier: values.number("forceMultiplier")?,
            unblockable: values.flag("unblockable")?,
        })
    }
}
