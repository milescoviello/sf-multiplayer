use std::error::Error;

use sf_game::MapWrapper;
use sf_level_editor::custom_map::CustomMap;
use sf_maps::draw::{Art, Scene};
use sf_maps::editor::CustomLevel;

pub fn scene(art: &mut Art, level: &CustomLevel) -> Result<Scene, Box<dyn Error>> {
    let (assets, files) = art.assets()?;
    let CustomMap { things, spawn_points } = CustomMap::build(&assets, level.clone(), MapWrapper::default(), false)?;
    Ok(Scene { spawn_points, ..art.scene_of(&files, &things)? })
}
