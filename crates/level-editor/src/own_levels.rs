use std::error::Error;
use std::path::Path;

use sf_game::{LocalWorkshopWrapper, MapWrapper, deserialize_level};
use sf_maps::assets::{AssetFiles, Assets};
use sf_maps::draw::{Art, MadeTree, Scene};
use sf_maps::editor::SaveableLevelObject;
use sf_maps::{BuiltByHand, EffectNumbers, GameMap, MapPack, NodeId, Source, Tree};

use crate::custom_map::CustomMap;

const FIRST_NUMBER_BEYOND_THE_SCENES: u32 = 1_000_000;
const COMES_FROM: [f32; 3] = [0.0, 0.0, -40.0];

pub struct OwnLevels {
    files: AssetFiles,
    built: Vec<CustomMap>,
}

/// The game makes each thing in the size of its prefab and only then gives it the size that was saved.
fn take_the_sizes_of_the_prefabs(
    tree: &mut Tree,
    places_in_file: &[NodeId],
    built: &CustomMap,
    assets: &Assets,
) -> Vec<(NodeId, [f32; 3])> {
    let mut sizes = vec![];
    for (number, (node, place)) in tree.nodes.iter_mut().zip(places_in_file).enumerate() {
        let Some(placed) = built.things.get(*place as usize).filter(|own| own.parent == Some(0)) else { continue };
        if let Some(prefab) = placed.of {
            sizes.push((number as NodeId, std::mem::replace(&mut node.scale, assets.things[prefab].scale)));
        }
    }
    sizes
}

impl OwnLevels {
    pub fn add_to(
        pack: &mut MapPack,
        levels: &[LocalWorkshopWrapper],
        effect_numbers: &EffectNumbers,
        art: &Art,
    ) -> Result<Option<Self>, Box<dyn Error>> {
        if levels.is_empty() {
            return Ok(None);
        }
        let (assets, files) = art.assets()?;
        let mut own = Self { files, built: vec![] };
        for level in levels {
            let Some(saved) = deserialize_level(&Path::new(&level.map_path).join("Level.bin")) else { continue };
            let map_size = saved.map_size_unless_missing();
            let seeds_from_the_clock = saved.objects.iter().any(SaveableLevelObject::has_valid_seed);
            let built = CustomMap::build(&assets, saved, MapWrapper::default())?;
            let MadeTree { mut tree, places_in_file, goes_at_once } =
                art.tree_of(&own.files, effect_numbers, &level.map_name, &built.things)?;
            let sizes_after_it_was_made = take_the_sizes_of_the_prefabs(&mut tree, &places_in_file, &built, &assets);
            let built_by_hand =
                Some(BuiltByHand { seeds_from_the_clock, sizes_after_it_was_made, goes_at_once, moves_to: COMES_FROM });
            pack.maps.push(GameMap {
                scene: FIRST_NUMBER_BEYOND_THE_SCENES + own.built.len() as u32,
                name: level.map_name.clone(),
                spawn_points: built.spawn_points.clone(),
                map_size,
                tree,
                places_in_file,
                built_by_hand,
                source: Some(Source::Folder(level.map_path.clone())),
                ..GameMap::default()
            });
            own.built.push(built);
        }
        Ok(Some(own))
    }

    pub fn scene(&self, art: &mut Art, number: u32) -> Option<sf_maps::Result<Scene>> {
        let place = number.checked_sub(FIRST_NUMBER_BEYOND_THE_SCENES)?;
        let CustomMap { things, spawn_points } = self.built.get(place as usize)?;
        let scene = art.scene_of(&self.files, things);
        Some(scene.map(|scene| Scene { spawn_points: spawn_points.clone(), ..scene }))
    }
}
