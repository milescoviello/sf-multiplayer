use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use crate::FromScript;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wobble {
    pub friction: f32,
    pub movement_multiplier: f32,
    pub input_velocity: f32,
    pub current_velocity: f32,
    pub current_value: f32,
}

impl FromScript for Wobble {
    const SCRIPT: &'static str = "Wobble";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            friction: values.number("friction")?,
            movement_multiplier: values.number("movementMultiplier")?,
            input_velocity: values.number("inputVelocity")?,
            current_velocity: values.number("currentVelocity")?,
            current_value: values.number("currentValue")?,
        })
    }
}

impl Wobble {
    pub(crate) fn fixed_update(&mut self) {
        const MOST_AT_ONCE: f32 = 0.1;
        const SHARE: f32 = 0.01;
        let missing = f64::from(self.input_velocity) - f64::from(self.current_value);
        let value = (missing * f64::from(SHARE) * f64::from(self.movement_multiplier)) as f32;
        self.current_velocity += value.clamp(-MOST_AT_ONCE, MOST_AT_ONCE);
        self.current_velocity *= self.friction;
        self.current_value += self.current_velocity;
    }
}
