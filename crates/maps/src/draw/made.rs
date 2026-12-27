use super::{Art, Scene, Shot};
use crate::extract::{Made, everything_made};
use crate::model::Makes;
use crate::unity::Result;

#[derive(Default)]
pub struct Pictures {
    pub effects: Vec<Shot>,
    pub spawnables: Vec<Scene>,
}

impl Art {
    pub fn makes(&mut self) -> Result<(Makes, Pictures)> {
        let Made { makes, effects, spawnables } = everything_made(&self.files)?;
        let effects = effects.iter().map(|prefab| self.shot_of(prefab)).collect::<Result<_>>()?;
        let spawnables = spawnables.iter().map(|prefab| Ok(self.prefab(prefab)?.copy_of(0))).collect::<Result<_>>()?;
        Ok((makes, Pictures { effects, spawnables }))
    }
}
