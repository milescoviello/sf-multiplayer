use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Curve, Result};

use super::curve;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigidbodyMovement {
    pub body: Option<usize>,
    pub force_multiplier: f32,
    pub movement_curve: Curve,
}

impl RigidbodyMovement {
    pub(crate) fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            body: values.part("rigidbody")?,
            force_multiplier: values.number("forceMultiplier")?,
            movement_curve: curve(values, "movementCurve")?,
        })
    }
}
