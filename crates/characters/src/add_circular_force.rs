use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{cross, direction};

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct AddCircularForce {
    pub amount: f32,
}

impl AddCircularForce {
    pub fn force(&self, position: Vec3, center: Vec3) -> Vec3 {
        const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
        direction(cross(RIGHT, position - center)) * self.amount
    }
}

impl FromScript for AddCircularForce {
    const SCRIPT: &'static str = "AddCircularForce";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { amount: values.number("amount")? })
    }
}
