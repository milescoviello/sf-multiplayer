use sf_physics::math::Vec3;
use sf_physics::script::distance;
use sf_stage::Stage;

use crate::anatomy::Limb;
use crate::fighter::Brawl;
use crate::health_handler::{Damage, HealthHandler};

pub(crate) fn go(brawl: &mut Brawl, stage: &mut Stage, position: Vec3) {
    const RANGE: f32 = 2.2;
    const DEADLY: f32 = 1000.0;
    for target in 0..brawl.fighters.len() {
        let fighter = &brawl.fighters[target];
        let Some(torso) = fighter.bodies.get(Limb::Torso as usize) else { continue };
        let torso = stage.scene.place_of_the_object(*torso).position;
        if !fighter.controller.can_fly && distance(position, torso) > RANGE {
            HealthHandler::take_damage(brawl, stage, target, Damage::by_nobody(DEADLY));
        }
    }
}
