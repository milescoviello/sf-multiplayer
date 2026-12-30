pub(crate) mod components;
pub(crate) mod hierarchy;
mod mesh;
pub(crate) mod scripts;
pub(crate) mod settings;
pub(crate) mod start_scene;
mod tree;
mod weapons;

use std::collections::HashMap;
use std::path::Path;

use crate::model::{GameMap, Makes, MapPack, PhysicsSettings, Tree};
use crate::unity::{GameFiles, LocalPointer, Pointer, Reader, Result, fail};
pub(crate) use hierarchy::Hierarchy;
pub(crate) use tree::TreeReader;
pub(crate) use weapons::drop_by_index;

pub(crate) const MAIN_SCENE: &str = "level0";
const WORLDS: [&str; 10] =
    ["Woods", "Desert", "Factory", "Castle", "Winter", "Western", "Laser", "Lava", "Xmas", "Halloween"];

pub struct Extracted {
    pub pack: MapPack,
    pub makes: Makes,
    pub ignored: Vec<String>,
}

pub fn physics_settings(game_data: &Path) -> Result<PhysicsSettings> {
    settings::physics(&GameFiles::open(game_data)?)
}

pub fn extract(game_data: &Path) -> Result<Extracted> {
    let files = GameFiles::open(game_data)?;
    let main = Hierarchy::scene(&files, MAIN_SCENE)?;
    let prefabs = prefabs(&files, &main)?;
    let names = spawnable_names(&prefabs);
    let mut reader = TreeReader::new(&files, &names);
    let mut makes = what_is_made(&mut reader, &prefabs)?;
    let weapons = weapons::weapons(&files, &main, &prefabs.character)?;
    let weapon_tiers = start_scene::weapon_tiers(&files, &main)?;
    let mut pack = MapPack { physics: settings::physics(&files)?, weapons, weapon_tiers, maps: vec![], start: None };
    for (world, scenes) in worlds(&main)? {
        for (index, scene) in scenes.into_iter().enumerate() {
            let map = map(&mut reader, scene, world, index + 1)?;
            pack.maps.push(map);
        }
    }
    pack.start = Some(start_scene::start_scene(&mut reader, &main)?);
    makes.effects = std::mem::take(&mut reader.effects);
    Ok(Extracted { pack, makes, ignored: reader.ignored.into_iter().collect() })
}

pub(crate) struct Made {
    pub(crate) makes: Makes,
    pub(crate) effects: Vec<Pointer>,
    pub(crate) spawnables: Vec<Pointer>,
}

pub fn makes(game_data: &Path) -> Result<Makes> {
    Ok(everything_made(&GameFiles::open(game_data)?)?.makes)
}

/// Effects are numbered as they are met, so every reading starts with these to give them the same numbers.
fn what_is_made(reader: &mut TreeReader, prefabs: &Prefabs) -> Result<Makes> {
    let mut makes = Makes::default();
    for (name, prefab) in &prefabs.spawnable {
        makes.spawnables.push(reader.tree(name, &Hierarchy::prefab(reader.files, prefab)?)?);
    }
    makes.shots = weapons::shots(reader, &prefabs.character)?;
    Ok(makes)
}

pub(crate) fn everything_made(files: &GameFiles) -> Result<Made> {
    let main = Hierarchy::scene(files, MAIN_SCENE)?;
    let prefabs = prefabs(files, &main)?;
    let names = spawnable_names(&prefabs);
    let mut reader = TreeReader::new(files, &names);
    let mut makes = what_is_made(&mut reader, &prefabs)?;
    makes.effects = reader.effects;
    let spawnables = prefabs.spawnable.into_iter().map(|(_, prefab)| prefab).collect();
    Ok(Made { makes, effects: reader.effect_prefabs, spawnables })
}

pub(crate) fn shaking_camera(files: &GameFiles, base: &Hierarchy) -> Result<Tree> {
    TreeReader::new(files, &HashMap::new()).tree("camera", base)
}

fn spawnable_names(prefabs: &Prefabs) -> HashMap<String, u16> {
    prefabs.spawnable.iter().enumerate().map(|(index, (name, _))| (name.clone(), index as u16)).collect()
}

pub fn dropped_weapons(game_data: &Path) -> Result<Vec<Option<Tree>>> {
    let files = GameFiles::open(game_data)?;
    let main = Hierarchy::scene(&files, MAIN_SCENE)?;
    let prefabs = prefabs(&files, &main)?;
    let nothing_spawns = HashMap::new();
    weapons::drops(&mut TreeReader::new(&files, &nothing_spawns), &prefabs.character)
}

pub(crate) struct Prefabs {
    pub(crate) character: Pointer,
    pub(crate) spawnable: Vec<(String, Pointer)>,
    pub(crate) placeable: Vec<(String, Pointer)>,
    pub(crate) themes: Vec<(String, Vec<Pointer>)>,
}

pub(crate) fn prefabs(files: &GameFiles, main: &Hierarchy) -> Result<Prefabs> {
    let (_, resources) = main.find_script("ResourcesManager")?;
    let (_, mut data) = scripts::open(resources.at.read()?)?;
    let character = data.pointer()?;
    let placeable = data.list(Reader::pointer)?;
    let themes = data.list(|data| {
        let name = data.string()?;
        data.script_bool()?;
        for _ in 0..3 {
            data.pointer()?;
        }
        let vegetation = data.list(Reader::pointer)?;
        Ok((name, vegetation))
    })?;
    let spawnable = data.list(Reader::pointer)?;
    data.finish()?;
    let resolve = |prefab: LocalPointer| -> Result<Pointer> {
        files.follow(&resources.at, prefab)?.map_or_else(|| fail("empty prefab reference"), Ok)
    };
    let named = |prefab: LocalPointer| -> Result<(String, Pointer)> {
        let prefab = resolve(prefab)?;
        Ok((components::game_object(prefab.read()?)?.name, prefab))
    };
    let themes = themes
        .into_iter()
        .map(|(name, vegetation)| {
            let vegetation = vegetation.into_iter().map(&resolve).collect::<Result<_>>()?;
            Ok((name, vegetation))
        })
        .collect::<Result<_>>()?;
    Ok(Prefabs {
        character: resolve(character)?,
        spawnable: spawnable.into_iter().map(named).collect::<Result<_>>()?,
        placeable: placeable.into_iter().map(named).collect::<Result<_>>()?,
        themes,
    })
}

fn worlds(main: &Hierarchy) -> Result<Vec<(&'static str, Vec<u32>)>> {
    let (_, selection) = main.find_script("LevelSelection")?;
    let (_, mut data) = scripts::open(selection.at.read()?)?;
    data.list(|data| Ok((data.i32()?, data.pointer()?)))?;
    data.i32()?;
    let lists = WORLDS.map(|world| data.list(Reader::u32).map(|scenes| (world, scenes)));
    lists.into_iter().collect()
}

fn map(reader: &mut TreeReader, scene: u32, world: &str, number: usize) -> Result<GameMap> {
    let level = format!("level{scene}");
    let hierarchy = Hierarchy::scene(reader.files, &level)?;
    let (_, info) = hierarchy.find_script("MapInfo")?;
    let (_, mut data) = scripts::open(info.at.read()?)?;
    let spawns = data.list(Reader::pointer)?;
    data.script_bool()?;
    let no_weapon_drops = data.script_bool()?;
    data.script_bool()?;
    let extra_weapon_delay = data.f32()?;
    data.pointer()?;
    data.list(Reader::string)?;
    data.finish()?;
    let mut spawn_points = Vec::new();
    for spawn in spawns {
        let Some(node) = hierarchy.owner(reader.files, &info.at, spawn)? else { return fail("missing spawn point") };
        spawn_points.push(hierarchy.nodes[node].transform.position);
    }
    let (tree, places_in_file) = reader.tree_and_places(&level, &hierarchy)?;
    reader.files.close(&level);
    let name = format!("{world}{number}");
    Ok(GameMap {
        scene,
        name,
        world: world.to_owned(),
        spawn_points,
        no_weapon_drops,
        extra_weapon_delay,
        tree,
        places_in_file,
        source: None,
    })
}

pub fn scripts_of(files: &GameFiles, level: &str) -> Result<Vec<(String, Vec<String>)>> {
    let hierarchy = Hierarchy::scene(files, level)?;
    let path_to = |node: usize| {
        let above = std::iter::successors(Some(node), |node| hierarchy.nodes[*node].parent);
        let mut names: Vec<&str> = above.map(|node| hierarchy.nodes[node].object.name.as_str()).collect();
        names.reverse();
        names.join("/")
    };
    let of = |node: usize| -> Vec<String> {
        let scripts = hierarchy.nodes[node].components.iter().filter_map(|component| component.script.as_deref());
        scripts.map(str::to_owned).collect()
    };
    Ok((0..hierarchy.nodes.len()).map(|node| (path_to(node), of(node))).filter(|(_, own)| !own.is_empty()).collect())
}
