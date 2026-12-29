use sf_physics::Scene;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::angle_degrees;

use super::Fighter;
use super::rig::{UP, accelerate, turned};
use crate::anatomy::{Anatomy, Limb};

impl Fighter {
    pub(super) fn balance(&self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const FORCE: f32 = 10_000.0;
        const FIRMER_WHEN_STILL: f32 = 1.5;
        if self.since_fallen <= 0.0 || !self.footing.is_grounded {
            return;
        }
        let [left, right] = [Limb::LeftLeg, Limb::RightLeg].map(|leg| turned(scene, self.body(leg), UP));
        let left_is_straighter = angle_degrees(left, UP) < angle_degrees(right, UP);
        let knee = self.body(if left_is_straighter { Limb::LeftKnee } else { Limb::RightKnee });
        let lean: Vec3 = left + right;
        let firmness = if self.pace.is_walking { 1.0 } else { FIRMER_WHEN_STILL };
        let push = vec3(lean.x, 0.0, lean.z) * FORCE * anatomy.balance.balance_force * firmness * seconds;
        accelerate(scene, knee, push);
    }
}
