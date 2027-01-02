use std::path::Path;

use serde::{Deserialize, Serialize};
use sf_characters::Anatomy;
use sf_maps::draw::Art;
use sf_maps::{EffectNumbers, Extracted, MapPack};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameFiles {
    pub pack: MapPack,
    pub anatomy: Anatomy,
    #[serde(default)]
    pub effect_numbers: EffectNumbers,
}

impl GameFiles {
    pub fn read(path: &Path) -> Result<Self, String> {
        let found = if path.is_dir() {
            Self::of_the_game(path).map_err(|error| error.to_string())
        } else {
            sf_maps::load(path).map_err(|error| error.to_string())
        };
        found.map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        sf_maps::save(self, path).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn of_the_game(data: &Path) -> sf_maps::Result<Self> {
        let Extracted { mut pack, makes, effect_numbers, .. } = sf_maps::extract(data)?;
        let mut art = Art::open(data)?;
        let (_, pictures) = art.makes()?;
        let anatomy = Anatomy::read(&sf_maps::character(data)?)?
            .with_drops(sf_maps::dropped_weapons(data)?)
            .with_shots(&art.shots()?)
            .with_makes(makes)
            .with_bursts(&pictures.effects);
        if let Some(start) = &mut pack.start {
            start.camera = Some(art.shaking_camera()?);
        }
        Ok(Self { pack, anatomy, effect_numbers })
    }
}
