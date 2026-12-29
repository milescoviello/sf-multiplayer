use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::Scene;

use super::FromScript;
use super::anatomy::Limb;
use super::fighter::rig::{UP, angle_degrees, turned};
use super::fighter::{Event, Fighter};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepController {
    pub leg_angle: f32,
    pub switch_time: f32,
    pub(crate) counter: f32,
}

impl FromScript for StepController {
    const SCRIPT: &'static str = "StepController";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { leg_angle: values.number("legAngle")?, switch_time: values.number("switchTime")?, counter: 0.0 })
    }
}

impl StepController {
    pub(crate) fn update(fighter: &mut Fighter, scene: &Scene, seconds: f32) {
        const ON_THE_GROUND: f32 = 0.1;
        let [right, left] = [Limb::RightLeg, Limb::LeftLeg].map(|leg| turned(scene, fighter.body(leg), UP));
        let Fighter { step_controller: own, info, events, .. } = fighter;
        own.counter += seconds;
        if angle_degrees(right, left) > own.leg_angle
            && own.counter > own.switch_time
            && info.since_grounded < ON_THE_GROUND
            && info.pace_state != 0
        {
            info.left_side_forward = !info.left_side_forward;
            own.counter = 0.0;
            events.push(Event::Stepped);
        }
    }
}
