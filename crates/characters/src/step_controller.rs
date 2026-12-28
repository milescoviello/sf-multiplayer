use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepController {
    pub leg_angle: f32,
    pub switch_time: f32,
}

impl FromScript for StepController {
    const SCRIPT: &'static str = "StepController";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { leg_angle: values.number("legAngle")?, switch_time: values.number("switchTime")? })
    }
}
