mod calls;
pub(crate) mod components;
pub(crate) mod hierarchy;
pub(crate) mod mesh;
pub(crate) mod scripts;
pub(crate) mod settings;
pub(crate) mod start_scene;
pub(crate) mod tree;
mod weapons;

use std::collections::HashMap;
use std::path::Path;

use crate::levels::Levels;
use crate::managed::{Settings, Value};
use crate::model::{EffectNumbers, GameMap, Makes, MapPack, NodeId, PhysicsSettings, Tree};
use crate::unity::{GameFiles, LocalPointer, Pointer, Reader, Result, fail};
pub(crate) use hierarchy::Hierarchy;
pub(crate) use tree::TreeReader;
pub(crate) use weapons::{SelectableDrop, selectable_drops};

pub(crate) const MAIN_SCENE: &str = "level0";
pub(crate) const EDITOR_SCENE: &str = "level103";
pub(crate) const PRESENT: &str = "packetgfx";

pub struct Extracted {
    pub pack: MapPack,
    pub makes: Makes,
    pub effect_numbers: EffectNumbers,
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
    let (mut makes, _) = what_is_made(&mut reader, &prefabs)?;
    let weapons = weapons::weapons(&files, &main, &prefabs.character)?;
    let weapon_tiers = start_scene::weapon_tiers(&files, &main)?;
    let levels = levels(&files, &main)?;
    let mut maps = Vec::new();
    for (world, scenes) in levels.of_the_worlds() {
        for (index, scene) in scenes.iter().enumerate() {
            maps.push(map(&mut reader, *scene, world, index + 1)?);
        }
    }
    let start = Some(start_scene::start_scene(&mut reader, &main)?);
    makes.effects = std::mem::take(&mut reader.effects);
    let pack = MapPack {
        physics: settings::physics(&files)?,
        weapons,
        levels,
        map_categories: map_categories(&main)?,
        weapon_tiers,
        maps,
        start,
    };
    let effect_numbers = reader.numbers_of_the_effects();
    Ok(Extracted { pack, makes, effect_numbers, ignored: reader.ignored.into_iter().collect() })
}

pub(crate) struct Made {
    pub(crate) makes: Makes,
    pub(crate) effects: Vec<(Pointer, Vec<NodeId>)>,
    pub(crate) places_in_shots: Vec<Vec<NodeId>>,
    pub(crate) spawnables: Vec<(Pointer, Vec<NodeId>)>,
}

pub fn makes(game_data: &Path) -> Result<Makes> {
    Ok(everything_made(&GameFiles::open(game_data)?)?.makes)
}

/// Effects are numbered as they are met, so every reading starts with these to give them the same numbers.
fn what_is_made(reader: &mut TreeReader, prefabs: &Prefabs) -> Result<(Makes, [Vec<Vec<NodeId>>; 2])> {
    let (mut makes, mut places) = (Makes::default(), Vec::new());
    for (name, prefab) in &prefabs.spawnable {
        let (tree, places_in_file) = reader.tree_and_places(name, &Hierarchy::prefab(reader.files, prefab)?)?;
        makes.spawnables.push(tree);
        places.push(places_in_file);
    }
    let mut places_in_shots = Vec::new();
    for shot in weapons::shots(reader, &prefabs.character)? {
        let (tree, places_in_file) = shot.unzip();
        makes.shots.push(tree);
        places_in_shots.push(places_in_file.unwrap_or_default());
    }
    let present = Hierarchy::prefab(reader.files, &reader.files.resource(PRESENT)?)?;
    makes.present = Some(reader.tree("Present", &present)?);
    Ok((makes, [places, places_in_shots]))
}

pub(crate) fn everything_made(files: &GameFiles) -> Result<Made> {
    let main = Hierarchy::scene(files, MAIN_SCENE)?;
    let prefabs = prefabs(files, &main)?;
    let names = spawnable_names(&prefabs);
    let mut reader = TreeReader::new(files, &names);
    let (mut makes, [places, places_in_shots]) = what_is_made(&mut reader, &prefabs)?;
    makes.effects = reader.effects;
    let spawnables = prefabs.spawnable.into_iter().map(|(_, prefab)| prefab).zip(places).collect();
    Ok(Made { makes, effects: reader.effect_prefabs, places_in_shots, spawnables })
}

pub(crate) fn shaking_camera(files: &GameFiles, base: &Hierarchy) -> Result<Tree> {
    TreeReader::new(files, &HashMap::new()).tree("camera", base)
}

pub(crate) fn spawnable_names(prefabs: &Prefabs) -> HashMap<String, u16> {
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
    pub(crate) themes: Vec<ThemeProps>,
}

pub(crate) struct ThemeProps {
    pub(crate) name: String,
    pub(crate) shall_tile: bool,
    pub(crate) background: Pointer,
    pub(crate) ground_material: Option<Pointer>,
    pub(crate) theme_material: Option<Pointer>,
    pub(crate) vegetation: Vec<Pointer>,
}

pub(crate) fn prefabs(files: &GameFiles, main: &Hierarchy) -> Result<Prefabs> {
    let (_, resources) = main.find_script("ResourcesManager")?;
    let (_, mut data) = scripts::open(resources.at.read()?)?;
    let character = data.pointer()?;
    let placeable = data.list(Reader::pointer)?;
    let themes = data.list(|data| {
        let (name, shall_tile) = (data.string()?, data.script_bool()?);
        let looks = [data.pointer()?, data.pointer()?, data.pointer()?];
        Ok((name, shall_tile, looks, data.list(Reader::pointer)?))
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
    let material = |material: LocalPointer| files.follow(&resources.at, material);
    let themes = themes.into_iter().map(|(name, shall_tile, [background, ground, theme], vegetation)| {
        Ok(ThemeProps {
            name,
            shall_tile,
            background: resolve(background)?,
            ground_material: material(ground)?,
            theme_material: material(theme)?,
            vegetation: vegetation.into_iter().map(&resolve).collect::<Result<_>>()?,
        })
    });
    let themes = themes.collect::<Result<_>>()?;
    Ok(Prefabs {
        character: resolve(character)?,
        spawnable: spawnable.into_iter().map(named).collect::<Result<_>>()?,
        placeable: placeable.into_iter().map(named).collect::<Result<_>>()?,
        themes,
    })
}

fn levels(files: &GameFiles, main: &Hierarchy) -> Result<Levels> {
    let (_, selection) = main.find_script("LevelSelection")?;
    let settings = Settings::new(files).read(files, &selection.at)?.values;
    let scenes = |name: &str| -> Result<Vec<u32>> {
        let Value::List(scenes) = settings.get(name)? else { return fail(format!("{name} is no list")) };
        let number = |scene: &Value| match scene {
            Value::Integer(scene) => u32::try_from(*scene).or_else(|_| fail(format!("{name} has scene {scene}"))),
            other => fail(format!("{name} has {other:?}")),
        };
        scenes.iter().map(number).collect()
    };
    Ok(Levels {
        forest: scenes("forestLevels")?,
        desert: scenes("desertLevels")?,
        factory: scenes("factoryLevels")?,
        castle: scenes("castleLevels")?,
        winter: scenes("winterLevels")?,
        western: scenes("westernLevels")?,
        laser: scenes("laserLevels")?,
        lava: scenes("lavaLevels")?,
        xmas: scenes("xmasLevels")?,
        halloween: scenes("halloweenLevels")?,
        rare: scenes("rareLevels")?,
        god: scenes("godLevels")?,
        multiplayer_black_list: scenes("multiplayerBlackList")?,
    })
}

fn map_categories(main: &Hierarchy) -> Result<Vec<String>> {
    let (manager, _) = main.find_script("GameManager")?;
    let is_a_category = |node: &usize| main.script(*node, "MapCategoryTAG").is_some();
    let categories = main.active_descendants(manager).into_iter().filter(is_a_category);
    Ok(categories.map(|node| main.nodes[node].object.name.clone()).collect())
}

fn map(reader: &mut TreeReader, scene: u32, world: &str, number: usize) -> Result<GameMap> {
    let level = format!("level{scene}");
    let hierarchy = Hierarchy::scene(reader.files, &level)?;
    let (_, info) = hierarchy.find_script("MapInfo")?;
    let (_, mut data) = scripts::open(info.at.read()?)?;
    let spawns = data.list(Reader::pointer)?;
    data.script_bool()?;
    let [no_weapon_drops, dont_spawn_bots] = [data.script_bool()?, data.script_bool()?];
    let extra_weapon_delay = data.f32()?;
    data.pointer()?;
    let meta_data = data.list(Reader::string)?;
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
        dont_spawn_bots,
        extra_weapon_delay,
        map_size: None,
        tree,
        places_in_file,
        meta_data,
        source: None,
        built_by_hand: None,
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
