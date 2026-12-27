use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug, Default)]
pub struct CheckForGroundCollision {
    pub is_grounded: bool,
}

impl FromScript for CheckForGroundCollision {
    const SCRIPT: &'static str = "CheckForGroundCollision";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { is_grounded: values.flag("isGrounded")? })
    }
}
