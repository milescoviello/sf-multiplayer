use sf_maps::Result;
use sf_maps::managed::Record;

use super::{FromScript, curve};

#[derive(Clone, Debug)]
pub struct GrabHandler {
    pub animation_length: f32,
    pub animation_curve: sf_maps::Curve,
    pub grab_strength: f32,
}

impl FromScript for GrabHandler {
    const SCRIPT: &'static str = "GrabHandler";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            animation_length: values.number("animationLength")?,
            animation_curve: curve(values, "animationCurve")?,
            grab_strength: values.number("grabStrength")?,
        })
    }
}
