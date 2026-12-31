use sf_physics::math::Vec3;
use sf_physics::script::distance;
use sf_stage::Stage;

use crate::anatomy::Limb;
use crate::fighter::Brawl;
use crate::health_handler::{Damage, HealthHandler};

pub(crate) fn go(brawl: &mut Brawl, stage: &mut Stage, position: Vec3) {
    const RANGE: f32 = 2.2;
    const DEADLY: f32 = 1000.0;
    for target in brawl.newest_first() {
        let fighter = &brawl.fighters[target];
        let torso = stage.scene.place_of_the_object(fighter.bodies[Limb::Torso as usize]).position;
        if !fighter.controller.can_fly && distance(position, torso) > RANGE {
            HealthHandler::take_damage(brawl, stage, target, Damage::by_nobody(DEADLY));
        }
    }
}
