use sf_physics::Scene;

use super::anatomy::Anatomy;
use super::fighter::Fighter;

pub struct Animations;

impl Animations {
    pub(crate) fn run(fighter: &Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        if fighter.info.since_fallen < 0.0 {
            return;
        }
        for (limb, joint_animation) in &anatomy.joint_animations {
            joint_animation.animate(fighter, *limb, scene, seconds);
        }
    }
}
