use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::rigidbody_movement::RigidbodyMovement;
use super::{FromScript, curve, records};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Standing {
    pub rigs_to_lift: Vec<RigidbodyMovement>,
    pub stand_force_curve: sf_maps::Curve,
    pub get_up_curve: sf_maps::Curve,
    pub stand_force_multiplier: f32,
    pub gravity_force_multiplier: f32,
    pub gravity: f32,
    pub duck_rig: Option<usize>,
}

impl FromScript for Standing {
    const SCRIPT: &'static str = "Standing";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            rigs_to_lift: records(values, "rigsToLift")?
                .into_iter()
                .map(RigidbodyMovement::from_values)
                .collect::<Result<_>>()?,
            stand_force_curve: curve(values, "standForceCurve")?,
            get_up_curve: curve(values, "getUpCurve")?,
            stand_force_multiplier: values.number("standForceMultiplier")?,
            gravity_force_multiplier: values.number("gravityForceMultiplayer")?,
            gravity: values.number("gravity")?,
            duck_rig: values.part("duckRig")?,
        })
    }
}
