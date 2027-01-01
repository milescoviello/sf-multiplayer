use serde::{Deserialize, Serialize};

use super::{Art, Scene, Shot};
use crate::extract::hierarchy::Hierarchy;
use crate::extract::{MAIN_SCENE, Made, everything_made, shaking_camera};
use crate::managed::Value;
use crate::model::{Makes, NodeId, Tree};
use crate::unity::{Result, fail};

#[derive(Default)]
pub struct Pictures {
    pub effects: Vec<Shot>,
    pub spawnables: Vec<Scene>,
    pub places_in_shots: Vec<Vec<NodeId>>,
    pub places_in_effects: Vec<Vec<NodeId>>,
    pub places_in_spawnables: Vec<Vec<NodeId>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShakingCamera {
    pub base: Tree,
    pub camera: [f32; 3],
    pub stand: [f32; 3],
    pub multiplier: f32,
}

impl Art {
    pub fn shaking_camera(&self) -> Result<ShakingCamera> {
        const BASE: &str = "ScreenShakeBase";
        const MAIN_CAMERA: &str = "Main Camera";
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let Some(base) = main.nodes.iter().position(|node| node.object.name == BASE) else {
            return fail("the game has no shaking camera");
        };
        let Some(place) = main.child(base, "cameraPosition") else { return fail("the shaking camera has no place") };
        let camera = main.nodes[place].transform.position;
        for node in main.nodes.iter().filter(|node| node.object.name == MAIN_CAMERA) {
            for script in node.components.iter().filter(|part| part.script.as_deref() == Some("FollowTransform")) {
                let settings = self.settings.read(&self.files, &script.at)?.values;
                let Value::Reference(target) = settings.get("target")? else { continue };
                if main.owner(&self.files, &script.at, *target)? == Some(place) {
                    let base = shaking_camera(&self.files, &main.branch(&self.files, BASE)?)?;
                    let stand = node.parent.map_or([0.0; 3], |stand| main.nodes[stand].transform.position);
                    return Ok(ShakingCamera { base, camera, stand, multiplier: settings.number("multiplier")? });
                }
            }
        }
        fail("no camera follows the shaking one")
    }

    pub fn makes(&mut self) -> Result<(Makes, Pictures)> {
        let Made { makes, effects, places_in_shots, spawnables } = everything_made(&self.files)?;
        let (effects, places_in_effects): (Vec<_>, _) = effects.into_iter().unzip();
        let effects = effects.iter().map(|prefab| self.shot_of(prefab)).collect::<Result<_>>()?;
        let (spawnables, places_in_spawnables): (Vec<_>, _) = spawnables.into_iter().unzip();
        let spawnables = spawnables.iter().map(|prefab| Ok(self.prefab(prefab)?.copy_of(0))).collect::<Result<_>>()?;
        Ok((makes, Pictures { effects, spawnables, places_in_shots, places_in_effects, places_in_spawnables }))
    }
}
