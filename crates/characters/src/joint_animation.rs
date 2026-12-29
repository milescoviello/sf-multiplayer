use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::fail;
use sf_maps::managed::Record;
use sf_physics::Scene;

use super::anatomy::Limb;
use super::fighter::Fighter;
use super::fighter::rig::{RIGHT, accelerate, accelerate_spin, direction, turned};
use super::{FromScript, records};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Push {
    TorqueAroundItsRight,
    ForceAlongTheVelocityOfTheHip,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimationInfo {
    pub push: Push,
    pub forward_force_multiplier: f32,
    pub back_force_multiplier: f32,
    pub is_left_side: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JointAnimation {
    pub animations: Vec<AnimationInfo>,
}

impl FromScript for JointAnimation {
    const SCRIPT: &'static str = "JointAnimation";

    fn from_values(values: &Record) -> Result<Self> {
        const TORQUE: i64 = 0;
        const FORCE: i64 = 1;
        const SELF_RIGHT: i64 = 3;
        const MAIN_BODY_VELOCITY: i64 = 9;
        let animation = |record: &Record| {
            let push = match (record.integer("type")?, record.integer("direction")?) {
                (TORQUE, SELF_RIGHT) => Push::TorqueAroundItsRight,
                (FORCE, MAIN_BODY_VELOCITY) => Push::ForceAlongTheVelocityOfTheHip,
                (kind, direction) => return fail(format!("a walk cycle of type {kind} and direction {direction}")),
            };
            Ok(AnimationInfo {
                push,
                forward_force_multiplier: record.number("forwardForceMultiplier")?,
                back_force_multiplier: record.number("backForceMultiplier")?,
                is_left_side: record.flag("isLeftSide")?,
            })
        };
        Ok(Self { animations: records(values, "animations")?.into_iter().map(animation).collect::<Result<_>>()? })
    }
}

impl JointAnimation {
    pub(crate) fn animate(&self, fighter: &Fighter, limb: usize, scene: &mut Scene, seconds: f32) {
        let rig = fighter.bodies[limb];
        let hip = scene.bodies[fighter.body(Limb::Hip)].velocity;
        let is_led_by_a_stick = !fighter.controller.is_ai && fighter.controller.has_control;
        let stick = if is_led_by_a_stick { fighter.input.movement[0].abs() } else { 1.0 };
        for animation in &self.animations {
            let is_back = fighter.info.left_side_forward == animation.is_left_side;
            let multiplier =
                -if is_back { animation.back_force_multiplier } else { animation.forward_force_multiplier };
            match animation.push {
                Push::TorqueAroundItsRight => {
                    let axis = turned(scene, rig, RIGHT);
                    accelerate_spin(scene, rig, axis * seconds * stick * multiplier);
                }
                Push::ForceAlongTheVelocityOfTheHip => {
                    accelerate(scene, rig, direction(hip) * seconds * stick * multiplier);
                }
            }
        }
    }
}
