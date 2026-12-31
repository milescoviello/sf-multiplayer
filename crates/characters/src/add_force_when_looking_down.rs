use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::angle_degrees;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct AddForceWhenLookingDown {
    pub force_amount: f32,
}

impl AddForceWhenLookingDown {
    pub fn force(&self, forward: Vec3) -> Vec3 {
        const DOWN: Vec3 = vec3(0.0, -1.0, 0.0);
        const WITHIN_DEGREES: f64 = 30.0;
        let share = (WITHIN_DEGREES - f64::from(angle_degrees(DOWN, forward))) / WITHIN_DEGREES;
        forward * (share as f32).clamp(0.0, 1.0) * self.force_amount
    }
}

impl FromScript for AddForceWhenLookingDown {
    const SCRIPT: &'static str = "AddForceWhenLookingDown";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { force_amount: values.number("forceAmount")? })
    }
}
