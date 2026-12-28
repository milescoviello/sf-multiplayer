use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterInformation {
    pub since_wall: f32,
    pub since_fallen: f32,
    pub since_thrown: f32,
    pub pace_state: i64,
    pub always_stand: bool,
}

impl FromScript for CharacterInformation {
    const SCRIPT: &'static str = "CharacterInformation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            since_wall: values.number("sinceWall")?,
            since_fallen: values.number("sinceFallen")?,
            since_thrown: values.number("sinceThrown")?,
            pace_state: values.integer("paceState")?,
            always_stand: values.flag("alwaysStand")?,
        })
    }
}
