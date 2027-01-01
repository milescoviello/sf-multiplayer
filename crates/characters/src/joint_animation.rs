use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::fail;
use sf_maps::managed::Record;
use sf_physics::Scene;
use sf_physics::math::Vec3;

use super::anatomy::Limb;
use super::fighter::Fighter;
use super::fighter::rig::{RIGHT, accelerate, accelerate_spin, direction, turned};
use super::{FromScript, records};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimationType {
    Torque,
    Force,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    CharacterRight,
    CharacterForward,
    CharacterUp,
    SelfRight,
    SelfForward,
    SelfUp,
    WorldRight,
    WorldForward,
    WorldUp,
    MainBodyVelocity,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimationInfo {
    pub animation_type: AnimationType,
    pub direction: Direction,
    pub forward_force_multiplier: f32,
    pub back_force_multiplier: f32,
    pub is_left_side: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JointAnimation {
    pub animations: Vec<AnimationInfo>,
}

impl AnimationType {
    fn from_integer(value: i64) -> Result<Self> {
        match value {
            0 => Ok(Self::Torque),
            1 => Ok(Self::Force),
            other => fail(format!("a walk cycle of type {other}")),
        }
    }
}

impl Direction {
    fn from_integer(value: i64) -> Result<Self> {
        Ok(match value {
            0 => Self::CharacterRight,
            1 => Self::CharacterForward,
            2 => Self::CharacterUp,
            3 => Self::SelfRight,
            4 => Self::SelfForward,
            5 => Self::SelfUp,
            6 => Self::WorldRight,
            7 => Self::WorldForward,
            8 => Self::WorldUp,
            9 => Self::MainBodyVelocity,
            other => return fail(format!("a walk cycle in direction {other}")),
        })
    }
}

impl FromScript for JointAnimation {
    const SCRIPT: &'static str = "JointAnimation";

    fn from_values(values: &Record) -> Result<Self> {
        let animation = |record: &Record| {
            Ok(AnimationInfo {
                animation_type: AnimationType::from_integer(record.integer("type")?)?,
                direction: Direction::from_integer(record.integer("direction")?)?,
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
            let vector = match animation.direction {
                Direction::SelfRight => turned(scene, rig, RIGHT),
                Direction::MainBodyVelocity => direction(hip),
                _ => Vec3::ZERO,
            };
            let push = vector * seconds * stick * multiplier;
            match animation.animation_type {
                AnimationType::Torque => accelerate_spin(scene, rig, push),
                AnimationType::Force => accelerate(scene, rig, push),
            }
        }
    }
}
