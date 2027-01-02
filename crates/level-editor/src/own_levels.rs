use std::error::Error;
use std::path::Path;

use sf_game::{LocalWorkshopWrapper, MapWrapper, deserialize_level};
use sf_maps::assets::{AssetFiles, Placed};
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
    things: &[Placed],
) -> Vec<(NodeId, [f32; 3])> {
    let mut sizes = vec![];
    for (number, (node, place)) in tree.nodes.iter_mut().zip(places_in_file).enumerate() {
        let Some(placed) = things.get(*place as usize).filter(|own| own.parent == Some(0)) else { continue };
        if let Some(size) = placed.size_of_the_prefab {
            sizes.push((number as NodeId, std::mem::replace(&mut node.scale, size)));
        }
    }
    sizes
}

pub fn map_of(
    things: &[Placed],
    name: &str,
    moves_to: [f32; 3],
    (art, files, effect_numbers): (&Art, &AssetFiles, &EffectNumbers),
) -> sf_maps::Result<GameMap> {
    let MadeTree { mut tree, places_in_file, goes_at_once } = art.tree_of(files, effect_numbers, name, things)?;
    let sizes_after_it_was_made = take_the_sizes_of_the_prefabs(&mut tree, &places_in_file, things);
    let built_by_hand =
        Some(BuiltByHand { seeds_from_the_clock: false, sizes_after_it_was_made, goes_at_once, moves_to });
    Ok(GameMap { name: name.to_owned(), tree, places_in_file, built_by_hand, ..GameMap::default() })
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
            let mut map = map_of(&built.things, &level.map_name, COMES_FROM, (art, &own.files, effect_numbers))?;
            map.built_by_hand.iter_mut().for_each(|own| own.seeds_from_the_clock = seeds_from_the_clock);
            pack.maps.push(GameMap {
                scene: FIRST_NUMBER_BEYOND_THE_SCENES + own.built.len() as u32,
                spawn_points: built.spawn_points.clone(),
                map_size,
                source: Some(Source::Folder(level.map_path.clone())),
                ..map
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
