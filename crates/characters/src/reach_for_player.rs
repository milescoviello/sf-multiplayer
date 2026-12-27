use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct ReachForPlayer {
    pub force: f32,
    pub self_force: f32,
    pub damage: f32,
    pub range: f32,
}

impl FromScript for ReachForPlayer {
    const SCRIPT: &'static str = "ReachForPlayer";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            force: values.number("force")?,
            self_force: values.number("selfForce")?,
            damage: values.number("damage")?,
            range: values.number("range")?,
        })
    }
}
