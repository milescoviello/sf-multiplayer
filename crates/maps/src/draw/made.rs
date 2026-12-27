use super::{Art, Scene};
use crate::extract::{Made, everything_made};
use crate::model::Makes;
use crate::unity::Result;

#[derive(Default)]
pub struct Pictures {
    pub effects: Vec<Scene>,
    pub spawnables: Vec<Scene>,
}

impl Art {
    pub fn makes(&mut self) -> Result<(Makes, Pictures)> {
        let Made { makes, effects, spawnables } = everything_made(&self.files)?;
        let mut pictures = |prefabs: Vec<_>| -> Result<Vec<Scene>> {
            prefabs.iter().map(|prefab| Ok(self.prefab(prefab)?.copy_of(0))).collect()
        };
        Ok((makes, Pictures { effects: pictures(effects)?, spawnables: pictures(spawnables)? }))
    }
}
