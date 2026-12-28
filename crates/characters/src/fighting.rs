use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::{FromScript, curve, records};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MoveTheseAsWell {
    pub body: Option<usize>,
    pub multiplier: f32,
}

impl MoveTheseAsWell {
    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { body: values.part("rig")?, multiplier: values.number("multiplier")? })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fighting {
    pub use_this_rig: Option<usize>,
    pub move_these_as_well: Vec<MoveTheseAsWell>,
    pub punch_force: f32,
    pub up_force_when_winding: f32,
    pub punch_curve: sf_maps::Curve,
    pub punch_time: f32,
    pub full_auto: bool,
    pub extra_hit_cooldown: f32,
    pub movement_multiplier: f32,
}

impl FromScript for Fighting {
    const SCRIPT: &'static str = "Fighting";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            use_this_rig: values.part("UseThisRig")?,
            move_these_as_well: records(values, "moveTheseAsWell")?
                .into_iter()
                .map(MoveTheseAsWell::from_values)
                .collect::<Result<_>>()?,
            punch_force: values.number("punchForce")?,
            up_force_when_winding: values.number("upForceWhenWinding")?,
            punch_curve: curve(values, "punchCurve")?,
            punch_time: values.number("punchTime")?,
            full_auto: values.flag("fullAuto")?,
            extra_hit_cooldown: values.number("extraHitCD")?,
            movement_multiplier: values.number("movementMultiplier")?,
        })
    }
}
