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
}

impl FromScript for GrabHandler {
    const SCRIPT: &'static str = "GrabHandler";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            is_grabbing: values.flag("isGrabbing")?,
            is_holding_something: values.flag("isHoldingSomething")?,
            is_holding_something_anchored: values.flag("isHoldingSomethingAnchored")?,
            is_carrying_something: values.flag("isCarryingSomething")?,
        })
    }
}

impl GrabHandler {
    pub(crate) fn end_grab(fighter: &mut Fighter) {
        let own = std::mem::take(&mut fighter.grab_handler);
        if own.is_holding_something_anchored {
            fighter.info.since_wall = 0.0;
        }
    }
}
