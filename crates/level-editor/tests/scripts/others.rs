use std::fs;
use std::path::{Path, PathBuf};

use sf_game::aspect_fix::{AspectFix, EditorsMapSize};
use sf_game::{MapType, MapWrapper, WorkshopMapsLoader};
use sf_level_editor::custom_level_wrapper::CustomLevelWrapper;
use sf_level_editor::level_editor_sprite;
use sf_level_editor::level_manager::LevelManager;
use sf_level_editor::resources_manager::ResourcesManager;
use sf_level_editor::scene::{Component, Scene, Thing};
use sf_level_editor::screenshot_handler::{ScreenshotCamera, render_frame_and_capture_screenshot};
use sf_level_editor::workshop_level_manager::{Surroundings, WorkshopLevelManager};
use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject, write_custom_level};
use sf_physics::math::vec3;

use crate::answers::{compare, yes};
use crate::dice::{Dice, fingerprint};
use crate::levels::{KNOWN, managers, prefab, saved, spot};
use crate::panels::{Shop, set_up_the_folders};
use crate::stage::{Stage, bits, less, share};

const THEIR_ROOT: &str = "C:/sf-workshop";

fn hanging(stage: &mut Stage, dice: &mut Dice) -> Thing {
    let own = prefab(stage, dice, "Lamp", &["MeshRenderer", "NetworkSyncableObject"]);
    let bulb = stage.inside(own, "bulb", &["ConfigurableJoint", "NetworkSyncableObject"]);
    stage.set_local_scale(bulb, vec3(1.0, 2.0, 0.5));
    own
}

fn saved_in_a_match(dice: &mut Dice) -> SaveableLevelObject {
    let own = saved(dice);
    if dice.one_in(3) { SaveableLevelObject { object_id: "lamp".into(), ..own } } else { own }
}

fn a_level(guns: u32, themes: u32, dice: &mut Dice) -> CustomLevel {
    let objects = dice.some(0, 5, |dice, _| saved_in_a_match(dice));
    let weapons = dice.some(0, 3, |dice, _| {
        let position = [spot(dice), spot(dice)];
        let known = guns + u32::from(dice.one_in(9));
        let weapon_index = dice.roll(known) as i32;
        SaveableWeaponObject { position, weapon_index, has_mirror_object: false, network_id: dice.roll(4) as i32 - 1 }
    });
    let most = if dice.one_in(9) { 5 } else { 4 };
    let spawn_points = dice.some(4, most, |dice, _| [spot(dice), spot(dice)]);
    let map_size = if dice.one_in(3) { 0.0 } else { share(dice, 20.0) };
    let known = themes + u32::from(dice.one_in(9));
    CustomLevel { spawn_points, objects, weapons, map_size, theme: dice.roll(known) as i32, version: None }
}

fn in_bytes(path: &str) -> Vec<u8> {
    let length = path.len();
    let length = if length < 0x80 { vec![length as u8] } else { vec![length as u8 | 0x80, (length >> 7) as u8] };
    [&length, path.as_bytes()].concat()
}

fn in_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect::<Vec<_>>().join("-")
}

fn some_custom_map(root: &str, dice: &mut Dice) -> MapWrapper {
    let map_type = dice.of(&[0, 1, 1, 2, 2, 2]);
    let map_data = if map_type == MapType::CustomLocal as u8 {
        in_bytes(&format!("{root}/own/CustomLevels/{}", dice.of(&["boat", "boat", "nowhere"])))
    } else {
        (1_000_001 + u64::from(dice.roll(3))).to_le_bytes().to_vec()
    };
    MapWrapper { map_type, map_data }
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("sf-{name}-{}", std::process::id()))
}

fn save_some_levels(root: &Path, guns: u32, themes: u32, dice: &mut Dice) -> std::io::Result<()> {
    for folder in ["own/CustomLevels/boat", "Workshop/Content/674940/1000001", "Workshop/Content/674940/1000002"] {
        let folder = root.join(folder);
        fs::create_dir_all(&folder)?;
        if !dice.one_in(9) {
            let level = write_custom_level(&a_level(guns, themes, dice)).expect("a level is written");
            fs::write(folder.join("Level.bin"), level)?;
        }
    }
    Ok(())
}

fn surroundings<'a>(
    resources: &'a ResourcesManager,
    editor: Option<&'a mut LevelManager>,
    is_network_match: bool,
) -> Surroundings<'a> {
    Surroundings { resources, editor, is_play_testing: false, is_network_match }
}

#[test]
fn a_map_of_the_editor_is_spawned_in_a_match_as_in_the_game() {
    let root = scratch("spawned");
    let folder = root.to_string_lossy().into_owned();
    compare("LevelEditor.WorkshopLevelManager", |dice, answers| {
        let mut stage = Stage::start(dice);
        stage.folder.clone_from(&folder);
        let paths = [&folder, THEIR_ROOT].map(|root| in_hex(&in_bytes(&format!("{root}/own/CustomLevels/boat"))));
        stage.other_words = vec![paths];
        let is_initialized = set_up_the_folders(&root, dice).expect("the folders are made");
        let mut shop = Shop { said: stage.said.clone(), is_initialized, folder: folder.clone() };
        let named = |index: usize| (if index == 0 { "GROUND" } else { KNOWN[index].0 }, KNOWN[index].1);
        let placeable = [0, 1, 2, 3, 4, 6].map(named).map(|(name, kinds)| prefab(&mut stage, dice, name, kinds));
        let placeable = [&placeable[..], &[hanging(&mut stage, dice)]].concat();
        let gun = ["WeaponPickUp", "Rigidbody", "BoxCollider"];
        stage.weapons = dice.some(1, 3, |dice, index| prefab(&mut stage, dice, &format!("Gun{index}"), &gun));
        let (resources, levels) = managers(&mut stage, dice, placeable);
        let mut levels = (!dice.chance()).then_some(levels);
        let is_network_match = dice.chance();
        let (own, of_the_shop) = (root.join("own/CustomLevels"), root.join("Workshop/Content/674940"));
        let mut loader = WorkshopMapsLoader::awake(own, of_the_shop).expect("the folders are there");
        loader.start(&mut shop).expect("the folders are there");
        let themes = resources.get_number_of_themes() as u32;
        save_some_levels(&root, stage.weapons.len() as u32, themes, dice).expect("the levels are saved");
        loader.is_downloading = dice.one_in(9);
        let mut own = WorkshopLevelManager::default();
        for _ in 0..3 {
            let map = some_custom_map(&folder, dice);
            let said = stage.said.clone();
            let map_size_action = &mut |size| said.push(format!("size {}", bits([size])));
            let around = surroundings(&resources, levels.as_mut(), is_network_match);
            let tried = own.load_custom_level(&map, &loader, map_size_action, around, &mut stage);
            stage.tell(answers);
            match tried {
                Ok(is_loaded) => answers.say(yes(is_loaded)),
                Err(_) => answers.ask("loads", None),
            }
            stage.end_the_frame();
            stage.tell_the_scene(answers);
        }
        if own.last_loaded_level.is_some() {
            let has_points = !dice.chance();
            let points = has_points.then(|| dice.some(3, 5, |dice, _| [share(dice, 9.0), share(dice, 9.0)]));
            let map = stage.create("alone");
            let around = &mut surroundings(&resources, levels.as_mut(), is_network_match);
            let points = points.as_deref();
            let spawned = WorkshopLevelManager::spawn_spawn_points(map, points, around, &mut |_, _| {}, &mut stage);
            stage.tell(answers);
            if spawned.is_err() {
                answers.ask("spawns", None);
            }
            stage.tell_the_scene(answers);
        }
    });
    fs::remove_dir_all(root).expect("the folder is ours");
}

#[test]
fn the_camera_fits_every_screen_as_in_the_game() {
    compare("LevelEditor.AspectFix", |dice, answers| {
        let mut stage = Stage::start(dice);
        let aspect = less(share(dice, 2.0), -1.0);
        let screen = [dice.of(&[640, 1280, 1921, 3440]), dice.of(&[480, 720, 1080])];
        let mut own = AspectFix::default();
        let map_size = dice.chance().then(|| less(share(dice, 10.0), -5.0));
        for index in 0..12 {
            if dice.one_in(3) {
                own.set_map_size(less(share(dice, 20.0), -5.0));
            }
            if dice.one_in(4) {
                own.scale = !own.scale;
            }
            let is_play_testing = dice.one_in(4);
            let editor = map_size.map(|map_size| EditorsMapSize { map_size, is_play_testing });
            answers.say(bits([own.update_size(editor, screen, aspect)]));
            let _: Thing = stage.with("eye", &["LevelEditorSprite"]);
            level_editor_sprite::start(Component(index), is_play_testing, &mut stage);
            stage.tell(answers);
        }
    });
}

#[test]
fn a_level_is_photographed_as_in_the_game() {
    let path = scratch("picture.png");
    compare("LevelEditor.ScreenshotHandler", |dice, answers| {
        let mut stage = Stage::start(dice);
        stage.photo.size = [dice.of(&[640, 1280, 1921]), dice.of(&[480, 720, 1080])];
        stage.photo.encoded = Some(([0; 2], vec![]));
        let photographer = stage.create("photographer");
        stage.set_active(photographer, false);
        let lens = stage.inside(photographer, "lens", &["Camera"]);
        let path = path.to_string_lossy();
        stage.other_words = vec![[path.clone().into_owned(), format!("{THEIR_ROOT}/picture.png")]];
        let own = ScreenshotCamera { object: photographer, camera: lens };
        render_frame_and_capture_screenshot(&path, own, &mut stage).expect("the picture is written");
        stage.tell(answers);
        let looks = stage.photo.looks_at.take();
        assert_eq!(fs::read(&*path).expect("the picture is there"), [1, 2, 3]);
        answers.say(format_args!("{} x010203 {}", yes(stage.is_on(photographer)), looks.len() * 2));
        let words = looks.iter().flatten().map(|own| format!("{:08x}", own.to_bits())).collect::<Vec<_>>();
        answers.say(format_args!("{:016x}", fingerprint(&words.join(" "))));
    });
    fs::remove_file(path).expect("the picture is ours");
}

#[test]
fn a_level_keeps_its_number_as_in_the_game() {
    compare("CustomLevelWrapper", |dice, answers| {
        let publish_id = u64::from(dice.roll(1_000_000));
        let map_size = dice.roll(20) as f32;
        let (spawn_points, objects, weapons) = (vec![], vec![], vec![]);
        let level = CustomLevel { spawn_points, objects, weapons, map_size, theme: 0, version: None };
        let own = CustomLevelWrapper::new(level, publish_id);
        answers.say(format_args!("{} {:08x}", own.publish_id, own.level_data.map_size.to_bits()));
    });
}
