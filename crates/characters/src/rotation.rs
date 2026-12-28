use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rotation {
    pub looking_right: bool,
    pub rotation_force: f32,
}

impl FromScript for Rotation {
    const SCRIPT: &'static str = "Rotation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { looking_right: values.flag("lookingRight")?, rotation_force: values.number("rotationForce")? })
    }
}
