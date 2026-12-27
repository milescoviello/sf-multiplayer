use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct AddCircularForce {
    pub amount: f32,
}

impl FromScript for AddCircularForce {
    const SCRIPT: &'static str = "AddCircularForce";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { amount: values.number("amount")? })
    }
}
