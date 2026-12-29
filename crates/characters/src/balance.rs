use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::Scene;
use sf_physics::math::vec3;

use super::FromScript;
use super::anatomy::Limb;
use super::fighter::Fighter;
use super::fighter::rig::{UP, accelerate, angle_degrees, turned};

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

impl Balance {
    pub(crate) fn update(&self, fighter: &Fighter, scene: &mut Scene, seconds: f32) {
        if fighter.info.since_fallen > 0.0 && fighter.info.is_grounded {
            self.stay_balanced(fighter, scene, seconds);
        }
    }

    fn stay_balanced(&self, fighter: &Fighter, scene: &mut Scene, seconds: f32) {
        const FORCE: f32 = 10_000.0;
        const FIRMER_WHEN_STILL: f32 = 1.5;
        let [left, right] = [Limb::LeftLeg, Limb::RightLeg].map(|leg| turned(scene, fighter.body(leg), UP));
        let left_is_straighter = angle_degrees(left, UP) < angle_degrees(right, UP);
        let knee = fighter.body(if left_is_straighter { Limb::LeftKnee } else { Limb::RightKnee });
        let lean = left + right;
        let firmness = if fighter.info.pace_state == 0 { FIRMER_WHEN_STILL } else { 1.0 };
        accelerate(scene, knee, vec3(lean.x, 0.0, lean.z) * FORCE * self.balance_force * firmness * seconds);
    }
}
