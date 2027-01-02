use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, fail};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script;
use sf_physics::unity::euler_degrees;

use super::FromScript;

const AXES: [Vec3; 3] = [vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[expect(non_camel_case_types, reason = "spelled as in the game")]
pub enum torgueForceDir {
    Up,
    Right,
    Forward,
}

impl torgueForceDir {
    fn from_integer(value: i64) -> Result<Self> {
        Ok(match value {
            0 => Self::Up,
            1 => Self::Right,
            2 => Self::Forward,
            other => return fail(format!("torque direction {other}")),
        })
    }

    fn axis(self) -> usize {
        match self {
            Self::Right => 0,
            Self::Up => 1,
            Self::Forward => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct KeepUpUsingDot {
    pub local_direction: torgueForceDir,
    pub world_direction: torgueForceDir,
    pub local_torque_direction: torgueForceDir,
    pub force: f32,
    pub dot_threshold: f32,
    pub cap: f32,
}

impl KeepUpUsingDot {
    pub(crate) fn torque(&self, rotation: Quat) -> Vec3 {
        let own = AXES.map(|axis| script::turn_vector(rotation, axis));
        let around = self.local_torque_direction.axis();
        let downward = -AXES[self.world_direction.axis()];
        if script::dot(own[self.local_direction.axis()], downward) <= self.dot_threshold {
            return Vec3::ZERO;
        }
        let degrees = euler_degrees(rotation).to_array()[around];
        if degrees > 0.0 && degrees < 180.0 {
            own[around] * -self.force * degrees.min(self.cap)
        } else {
            own[around] * self.force * (degrees - 360.0).abs().min(self.cap)
        }
    }
}

impl FromScript for KeepUpUsingDot {
    const SCRIPT: &'static str = "KeepUpUsingDot";

    fn from_values(values: &Record) -> Result<Self> {
        let direction = |name: &str| values.integer(name).and_then(torgueForceDir::from_integer);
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
