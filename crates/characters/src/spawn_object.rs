use serde::{Deserialize, Serialize};
use sf_maps::{Call, CallAction, Part, Tree};
use sf_physics::math::{Quat, Transform};
use sf_stage::Stage;

use crate::devices::Source;
use crate::fighter::Brawl;
use crate::shots::Bullet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct SpawnObject {
    pub(crate) obj: usize,
    pub(crate) can_only_be_called_once: bool,
    pub(crate) identity_rotation: bool,
    pub(crate) mirror_layers: bool,
}

impl SpawnObject {
    pub(crate) fn called_by(calls: &[Call], tree: &Tree) -> Option<Self> {
        let call = calls.iter().find(|call| call.action == CallAction::SpawnObject)?;
        tree.nodes.get(call.node as usize)?.parts.iter().find_map(|part| match part {
            Part::SpawnObject(own) => Some(Self {
                obj: usize::from(own.obj?),
                can_only_be_called_once: own.can_only_be_called_once,
                identity_rotation: own.identity_rotation,
                mirror_layers: own.mirror_layers,
            }),
            _ => None,
        })
    }

    pub(crate) fn go(self, brawl: &mut Brawl, stage: &mut Stage, bullet: &mut Bullet, controller: Option<usize>) {
        if bullet.has_spawned_its_object {
            return;
        }
        let rotation = if self.identity_rotation { Quat::IDENTITY } else { bullet.turn };
        let place = Transform { position: bullet.at, rotation };
        let source = Source::Effect(self.obj);
        if brawl.fire_bullets(stage, source, place, (None, controller.filter(|_| self.mirror_layers)), None) {
            if let Some(volley) = brawl.volleys.last_mut() {
                volley.goes_with_the_level = true;
            }
        } else if let Some(device) = brawl.make(stage, source, place, None).and_then(|id| brawl.devices.get_mut(&id)) {
            device.level.go_with_the_level();
        }
        bullet.has_spawned_its_object = self.can_only_be_called_once;
    }
}
