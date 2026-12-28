use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Balance {
    pub balance_force: f32,
}

impl FromScript for Balance {
    const SCRIPT: &'static str = "Balance";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { balance_force: values.number("balanceForce")? })
    }
}
