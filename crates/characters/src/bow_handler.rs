use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct BowHandler {
    pub draw_amount: f32,
    pub velocity_increase: f32,
}

impl FromScript for BowHandler {
    const SCRIPT: &'static str = "BowHandler";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { draw_amount: values.number("drawAmount")?, velocity_increase: values.number("velocityIncrease")? })
    }
}
