use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct AddForceByWobble {
    pub amount: f32,
}

impl FromScript for AddForceByWobble {
    const SCRIPT: &'static str = "AddForceByWobble";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { amount: values.number("amount")? })
    }
}
