use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spin {
    pub degrees_per_second: [f32; 3],
    pub only_when_shooting: bool,
}

impl FromScript for Spin {
    const SCRIPT: &'static str = "Spin";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { degrees_per_second: values.vector("spinVector")?, only_when_shooting: values.flag("whenShoot")? })
    }
}
