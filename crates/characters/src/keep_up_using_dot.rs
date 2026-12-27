use sf_maps::managed::Record;
use sf_maps::{Result, fail};

use super::FromScript;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TorqueDirection {
    Up,
    Right,
    Forward,
}

impl TorqueDirection {
    fn from_integer(value: i64) -> Result<Self> {
        Ok(match value {
            0 => Self::Up,
            1 => Self::Right,
            2 => Self::Forward,
            other => return fail(format!("torque direction {other}")),
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct KeepUpUsingDot {
    pub local_direction: TorqueDirection,
    pub world_direction: TorqueDirection,
    pub local_torque_direction: TorqueDirection,
    pub force: f32,
    pub dot_threshold: f32,
    pub cap: f32,
}

impl FromScript for KeepUpUsingDot {
    const SCRIPT: &'static str = "KeepUpUsingDot";

    fn from_values(values: &Record) -> Result<Self> {
        let direction = |name: &str| values.integer(name).and_then(TorqueDirection::from_integer);
        Ok(Self {
            local_direction: direction("localDirection")?,
            world_direction: direction("worldDirection")?,
            local_torque_direction: direction("localTorgueDirection")?,
            force: values.number("force")?,
            dot_threshold: values.number("dotThreshold")?,
            cap: values.number("cap")?,
        })
    }
}
