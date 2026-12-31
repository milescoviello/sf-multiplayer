use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;
use super::fighter::Fighter;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GrabHandler {
    pub is_grabbing: bool,
    pub is_holding_something: bool,
    pub is_holding_something_anchored: bool,
    pub is_carrying_something: bool,
    pub grab_strength: f32,
}

impl FromScript for GrabHandler {
    const SCRIPT: &'static str = "GrabHandler";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            is_grabbing: values.flag("isGrabbing")?,
            is_holding_something: values.flag("isHoldingSomething")?,
            is_holding_something_anchored: values.flag("isHoldingSomethingAnchored")?,
            is_carrying_something: values.flag("isCarryingSomething")?,
            grab_strength: values.number("grabStrength")?,
        })
    }
}

impl GrabHandler {
    pub(crate) fn fixed_update(fighter: &mut Fighter, seconds: f32) {
        const GROWS_PER_SECOND: f64 = 0.3_f32 as f64;
        let strength = &mut fighter.grab_handler.grab_strength;
        let grown = f64::from(*strength) + f64::from(seconds) * GROWS_PER_SECOND;
        *strength = (grown as f32).clamp(-0.5, 1.0);
        if *strength < 0.0 {
            Self::end_grab(fighter);
        }
    }

    pub(crate) fn weaken(&mut self, damage: f32) {
        const DAMAGE_PER_STRENGTH: f64 = 25.0;
        self.grab_strength = (f64::from(self.grab_strength) - f64::from(damage) / DAMAGE_PER_STRENGTH) as f32;
    }

    pub(crate) fn end_grab(fighter: &mut Fighter) {
        let grab_strength = fighter.grab_handler.grab_strength;
        let own = std::mem::replace(&mut fighter.grab_handler, Self { grab_strength, ..Self::default() });
        if own.is_holding_something_anchored {
            fighter.info.since_wall = 0.0;
        }
    }
}
