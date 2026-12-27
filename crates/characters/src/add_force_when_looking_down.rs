use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct AddForceWhenLookingDown {
    pub force_amount: f32,
}

impl FromScript for AddForceWhenLookingDown {
    const SCRIPT: &'static str = "AddForceWhenLookingDown";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { force_amount: values.number("forceAmount")? })
    }
}
