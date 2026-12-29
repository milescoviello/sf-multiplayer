use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::{Vec3, vec3};

use super::FromScript;

const UP: Vec3 = vec3(0.0, 1.0, 0.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AddForceByWobble {
    pub rig: Option<usize>,
    pub amount: f32,
}

impl FromScript for AddForceByWobble {
    const SCRIPT: &'static str = "AddForceByWobble";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { rig: values.part("rig")?, amount: values.number("amount")? })
    }
}

impl AddForceByWobble {
    pub(crate) fn force(&self, current_velocity: f32) -> Vec3 {
        UP * self.amount * current_velocity
    }
}
