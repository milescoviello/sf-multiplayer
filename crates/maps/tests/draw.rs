use std::collections::BTreeSet;
use std::path::PathBuf;

use sf_maps::draw::Art;

const SCENES: u32 = 125;

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn everything_the_game_draws_with_can_be_read() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let mut art = Art::open(&data).expect("the game's files");
    let mut drawables = 0;
    let mut particles = 0;
    let mut numbered = 0;
    for number in 0..SCENES {
        let scene = art.scene(number).unwrap_or_else(|error| panic!("level{number}: {error}"));
        drawables += scene.drawables.len();
        particles += scene.particles.len();
        numbered += scene.nodes.iter().filter(|node| node.network_index.is_some()).count();
    }
    let shaders: BTreeSet<&str> = art.materials().iter().map(|material| material.shader.as_str()).collect();
    assert!((art.gravity().expect("the physics settings") + 20.0).abs() < f32::EPSILON);
    assert_eq!(drawables, 8951 + 6752);
    assert!(particles > 1500, "{particles} particle systems");
    assert!(numbered >= 684 + 2835, "{numbered} objects with a network number");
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
