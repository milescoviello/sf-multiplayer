use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::UnityRandom;
use sf_maps::managed::Record;
use sf_physics::Scene;
use sf_stage::{Coroutines, Yield};

use super::anatomy::Limb;
use super::fighter::Fighter;
use super::fighter::rig::{UP, angle_degrees, turned};
use super::{Clips, FromScript, count};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepController {
    pub leg_angle: f32,
    pub switch_time: f32,
    pub steps: i32,
    pub(crate) counter: f32,
    #[serde(skip)]
    pub(crate) coroutines: Coroutines<()>,
}

impl FromScript for StepController {
    const SCRIPT: &'static str = "StepController";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            leg_angle: values.number("legAngle")?,
            switch_time: values.number("switchTime")?,
            steps: count(values, "steps")?,
            counter: 0.0,
            coroutines: Coroutines::default(),
        })
    }
}

impl StepController {
    pub(crate) fn update(fighter: &mut Fighter, scene: &Scene, seconds: f32) {
        const ON_THE_GROUND: f32 = 0.1;
        const SECONDS_TO_THE_SOUND: f32 = 0.1;
        let [right, left] = [Limb::RightLeg, Limb::LeftLeg].map(|leg| turned(scene, fighter.body(leg), UP));
        let Fighter { step_controller: own, info, .. } = fighter;
        own.coroutines.begin_a_frame(seconds);
        own.counter += seconds;
        if angle_degrees(right, left) > own.leg_angle
            && own.counter > own.switch_time
            && info.since_grounded < ON_THE_GROUND
            && info.pace_state != 0
        {
            info.left_side_forward = !info.left_side_forward;
            own.counter = 0.0;
            own.coroutines.wait(Yield::WaitForSeconds(SECONDS_TO_THE_SOUND), ());
        }
    }

    pub(crate) fn play_step_sound(fighter: &mut Fighter, random: &mut UnityRandom) {
        let (due, steps) = (fighter.step_controller.coroutines.due_after_the_updates(), fighter.step_controller.steps);
        if fighter.controller.has_control {
            let volume = 0.2 * fighter.input.movement[0].abs();
            for () in due {
                fighter.play_one_shot(random, Clips::Steps, steps, volume);
            }
        }
    }
}
