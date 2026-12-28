use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::fail;
use sf_maps::managed::Record;

use super::{FromScript, records};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Push {
    TurnsAroundItsRight,
    FollowsTheHip,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Swing {
    pub push: Push,
    pub forward: f32,
    pub back: f32,
    pub is_left: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JointAnimation {
    pub swings: Vec<Swing>,
}

impl FromScript for JointAnimation {
    const SCRIPT: &'static str = "JointAnimation";

    fn from_values(values: &Record) -> Result<Self> {
        const TORQUE: i64 = 0;
        const FORCE: i64 = 1;
        const SELF_RIGHT: i64 = 3;
        const MAIN_BODY_VELOCITY: i64 = 9;
        let swing = |record: &Record| {
            let push = match (record.integer("type")?, record.integer("direction")?) {
                (TORQUE, SELF_RIGHT) => Push::TurnsAroundItsRight,
                (FORCE, MAIN_BODY_VELOCITY) => Push::FollowsTheHip,
                (kind, direction) => return fail(format!("a walk cycle of type {kind} and direction {direction}")),
            };
            Ok(Swing {
                push,
                forward: record.number("forwardForceMultiplier")?,
                back: record.number("backForceMultiplier")?,
                is_left: record.flag("isLeftSide")?,
            })
        };
        Ok(Self { swings: records(values, "animations")?.into_iter().map(swing).collect::<Result<_>>()? })
    }
}
