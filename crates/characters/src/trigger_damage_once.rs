use sf_maps::Part;
use sf_physics::math::Vec3;
use sf_physics::{BodyId, Push};
use sf_stage::Stage;

use crate::anatomy::Limb;
use crate::fighter::Brawl;
use crate::health_handler::{Damage, HealthHandler};

#[derive(Clone, Debug, Default)]
pub(crate) struct TriggerDamageOnce {
    controllers: Vec<usize>,
}

impl TriggerDamageOnce {
    pub(crate) fn on_trigger_stay(
        brawl: &mut Brawl,
        stage: &mut Stage,
        (device, node): (u64, usize),
        body: BodyId,
        forward: Vec3,
    ) {
        if brawl.body_part(body).is_none() {
            return;
        }
        let Some((target, _)) = brawl.owners.get(&body).copied() else { return };
        let Some(device) = brawl.devices.get_mut(&device) else { return };
        let values = device.level.tree.nodes[node].parts.iter().find_map(|part| match *part {
            Part::TriggerDamageOnce { damage, force, shake } => Some((damage, force, shake)),
            _ => None,
        });
        let Some((damage, force, shake)) = values else { return };
        let own = device.trigger_damages_once.entry(node).or_default();
        if own.controllers.contains(&target) || brawl.fighters[target].is_moved_elsewhere() {
            return;
        }
        own.controllers.push(target);
        if damage != 0.0 {
            HealthHandler::take_damage(brawl, stage, target, Damage::by_nobody(damage));
        }
        if force != 0.0 {
            let torso = brawl.fighters[target].bodies[Limb::Torso as usize];
            stage.scene.bodies[torso].shove(forward * force, Push::Velocity);
        }
        brawl.shakes.push(forward * shake);
    }
}
