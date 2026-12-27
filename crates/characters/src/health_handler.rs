use sf_maps::Result;
use sf_maps::managed::Record;

use super::FromScript;

#[derive(Clone, Debug)]
pub struct HealthHandler {
    pub health: f32,
}

impl FromScript for HealthHandler {
    const SCRIPT: &'static str = "HealthHandler";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { health: values.number("health")? })
    }
}
