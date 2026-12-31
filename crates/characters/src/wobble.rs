use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::Vec3;
use sf_physics::script::lerp;

use crate::FromScript;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wobble {
    pub friction: f32,
    pub movement_multiplier: f32,
    pub input_velocity: f32,
    pub current_velocity: f32,
    pub current_value: f32,
    #[serde(default)]
    pub lerp_back_speed: f32,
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
            lerp_back_speed: values.number("lerpBackSpeed")?,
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
        if self.lerp_back_speed > 0.0 {
            self.input_velocity = lerp(self.input_velocity, 0.0, self.lerp_back_speed);
        }
    }

    fn push(&mut self, velocity_along: f32, multiplier: f32) {
        let pushed = f64::from(velocity_along) * f64::from(multiplier);
        self.input_velocity = (f64::from(self.input_velocity) + pushed) as f32;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WobbleTrigger {
    pub multiplier: f32,
}

impl WobbleTrigger {
    pub fn on_trigger_stay(&self, wobble: &mut Wobble, velocity_of_the_other: Vec3) {
        wobble.push(velocity_of_the_other.z, self.multiplier);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RigidWobble;

impl RigidWobble {
    pub fn update(wobble: &mut Wobble, velocity_of_the_rig: Vec3) {
        const MULTIPLIER: f32 = 0.01;
        wobble.push(velocity_of_the_rig.z, MULTIPLIER);
    }
}
