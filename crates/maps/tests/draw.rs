use std::collections::BTreeSet;
use std::path::PathBuf;

use sf_maps::draw::{Art, Node, PixelFormat, Scene, ShotEventAction};

const SCENES: u32 = 125;

#[test]
fn a_copy_of_a_part_keeps_what_hangs_on_it_and_what_animations_change() {
    let node = |parent| Node {
        name: String::new(),
        parent,
        active: true,
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        scripts: vec![],
        layer: 0,
        mass: None,
    };
    let scene = Scene {
        nodes: vec![node(None), node(None), node(Some(1)), node(Some(0))],
        animated: [2, 3].into(),
        switched: [2].into(),
        other_sprites: [(2, vec![Some(7)])].into(),
        follows: vec![(2, 1), (3, 0)],
        ..Scene::default()
    };
    let copy = scene.copy_of(1);
    assert_eq!(copy.sources, [1, 2]);
    assert_eq!((copy.animated, copy.switched), ([1].into(), [1].into()));
    assert_eq!((copy.other_sprites, copy.follows), ([(1, vec![Some(7)])].into(), vec![(1, 0)]));
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn everything_the_game_draws_with_can_be_read() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let mut art = Art::open(&data).expect("the game's files");
    let mut drawables = 0;
    let mut particles = 0;
    for number in 0..SCENES {
        let scene = art.scene(number).unwrap_or_else(|error| panic!("level{number}: {error}"));
        drawables += scene.drawables.len();
        particles += scene.particles.len();
    }
    let shaders: BTreeSet<&str> = art.materials().iter().map(|material| material.shader.as_str()).collect();
    assert!((art.gravity().expect("the physics settings") + 20.0).abs() < f32::EPSILON);
    assert_eq!(drawables, 8951 + 6752);
    assert!(particles > 1500, "{particles} particle systems");
    assert!(shaders.contains("Unlit/Color") && shaders.contains("Standard") && shaders.contains("Sprites/Default"));
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn the_stick_figure_is_five_lines_through_its_bodies() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let mut art = Art::open(&data).expect("the game's files");
    let figure = art.character().expect("the character");
    let name = |node: &usize| figure.nodes[figure.nodes[*node].parent.expect("a parent")].name.as_str();
    let lines: Vec<Vec<&str>> = figure
        .lines
        .iter()
        .filter(|(node, _)| figure.nodes[*node].active && name(node) == "Renderers")
        .map(|(_, line)| line.through.iter().map(name).collect())
        .collect();
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert!(lines.contains(&vec!["Hip", "Leg_Left", "Knee_Left"]), "{lines:?}");
    assert_eq!(art.player_colors().expect("the players' colours").len(), 4);
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn weapons_can_be_drawn_in_a_hand_and_on_the_ground() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let mut art = Art::open(&data).expect("the game's files");
    let dropped = art.dropped_weapons().expect("the weapons");
    assert_eq!(dropped.len(), 65);
    for (index, weapon) in dropped.iter().enumerate() {
        let weapon = weapon.as_ref().unwrap_or_else(|| panic!("weapon {index} drops nothing"));
        assert!(weapon.drawables.iter().any(|drawable| drawable.enabled), "weapon {index} cannot be seen");
    }
    let character = art.character().expect("the character");
    let sword = character.nodes.iter().position(|node| node.name == "2 Sword").expect("the sword");
    let sword = character.copy_of(sword);
    assert!(sword.nodes[0].active && sword.drawables.len() >= 2 && sword.nodes[1].parent == Some(0));
    let presents = art.presents().expect("the presents");
    assert!(presents.len() > 1 && presents.iter().all(|present| present.drawables.len() == 1));
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn every_shot_has_its_flight_and_trail() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let mut art = Art::open(&data).expect("the game's files");
    let shots = art.shots().expect("the shots");
    let flying: Vec<_> = shots.iter().flatten().filter(|shot| !shot.flights.is_empty()).collect();
    assert_eq!((shots.len(), flying.len()), (65, 51));
    let pistol = shots[0].as_ref().expect("the pistol shoots");
    assert_eq!((pistol.flights[0].forward.speed, pistol.seconds, pistol.scene.trails[0].1.seconds), (120.0, 5.0, 0.05));
    assert_eq!(shots[10].as_ref().map(|shotgun| shotgun.flights.len()), Some(5));
    let trails = flying.iter().flat_map(|shot| &shot.scene.trails);
    assert!(trails.map(|(_, trail)| trail.material).all(|material| material.is_some()));
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn dithering_uses_all_sixty_four_game_textures() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let mut art = Art::open(&data).expect("the game's files");
    let images = art.dither_images().expect("the dither textures");
    assert_eq!(images.len(), 64);
    for (index, image) in images.iter().enumerate() {
        assert_eq!(image.name, format!("LDR_LLL1_{index}"));
        assert_eq!((image.width, image.height, image.format, image.levels.len()), (64, 64, PixelFormat::Alpha8, 1));
        assert!(!image.smooth && image.repeats);
    }
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn what_is_switched_off_in_the_files_does_not_run() {
    const WAVES: usize = 54;
    const WESTERN: u32 = 62;
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let mut art = Art::open(&data).expect("the game's files");
    let runs =
        |scene: &Scene, script: &str| scene.nodes.iter().any(|node| node.scripts.iter().any(|own| **own == *script));
    let shots = art.shots().expect("the shots");
    let waves = &shots[WAVES].as_ref().expect("the shot of the waves").scene;
    assert!(!runs(waves, "MimicRotationParticle") && runs(waves, "ProjectileCollision"));
    let map = art.scene(WESTERN).expect("a map");
    assert!(runs(&map, "BackGround"), "the game switches it on when it brings the map in");
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn a_pumpkin_switches_its_sound_on_and_its_look_off_where_it_hits() {
    const PUMPKIN: usize = 59;
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let shots = Art::open(&data).expect("the game's files").shots().expect("the shots");
    let calls = &shots[PUMPKIN].as_ref().expect("the shot of the pumpkin").events[0].hit;
    let switches: Vec<_> = calls.iter().map(|call| call.action).filter(|call| *call != ShotEventAction::Play).collect();
    assert_eq!(switches, [ShotEventAction::SetActive(false), ShotEventAction::SetEnabled(true)]);
}
