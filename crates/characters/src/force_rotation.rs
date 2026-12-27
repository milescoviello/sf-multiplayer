use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct ForceRotation {
    pub turn_speed: f32,
    pub friction: f32,
    pub cap: f32,
    pub ai_target: bool,
}

impl FromScript for ForceRotation {
    const SCRIPT: &'static str = "ForceRotation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            turn_speed: values.number("turnSpeed")?,
            friction: values.number("friction")?,
            cap: values.number("cap")?,
            ai_target: values.flag("aiTarget")?,
        })
    }
}
