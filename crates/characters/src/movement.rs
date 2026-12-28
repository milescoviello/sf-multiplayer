use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::rigidbody_movement::RigidbodyMovement;
use super::{FromScript, records};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Movement {
    pub rigs_to_move: Vec<RigidbodyMovement>,
    pub force_multiplier: f32,
    pub jump_force_multiplier: f32,
    pub jump_time: f32,
    pub fly_velocity: [f32; 3],
}

impl FromScript for Movement {
    const SCRIPT: &'static str = "Movement";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            rigs_to_move: records(values, "rigsToMove")?
                .into_iter()
                .map(RigidbodyMovement::from_values)
                .collect::<Result<_>>()?,
            force_multiplier: values.number("forceMultiplier")?,
            jump_force_multiplier: values.number("jumpForceMultiplier")?,
            jump_time: values.number("jumpTime")?,
            fly_velocity: values.vector("flyVelocity")?,
        })
    }
}
