use sf_maps::managed::Record;
use sf_maps::{Result, fail};

use super::FromScript;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Right,
    Up,
    Forward,
}

#[derive(Clone, Copy, Debug)]
pub struct AddForceOverTime {
    pub direction: Direction,
    pub amount: f32,
}

impl FromScript for AddForceOverTime {
    const SCRIPT: &'static str = "AddForceOverTime";

    fn from_values(values: &Record) -> Result<Self> {
        let direction = match values.integer("direction")? {
            0 => Direction::Right,
            1 => Direction::Up,
            2 => Direction::Forward,
            other => return fail(format!("force direction {other}")),
        };
        Ok(Self { direction, amount: values.number("amount")? })
    }
}
