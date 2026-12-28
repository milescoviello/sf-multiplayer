use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigidbodySettings {
    pub drag: f32,
    pub max_angular_velocity: f32,
    pub weight_multiplier: f32,
}

impl FromScript for RigidbodySettings {
    const SCRIPT: &'static str = "RigidbodySettings";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            drag: values.number("drag")?,
            max_angular_velocity: values.number("maxAngularVelocity")?,
            weight_multiplier: values.number("weightMultiplier")?,
        })
    }
}
