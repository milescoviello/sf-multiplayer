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
    for number in 0..SCENES {
        drawables += art.scene(number).unwrap_or_else(|error| panic!("level{number}: {error}")).drawables.len();
    }
    let shaders: BTreeSet<&str> = art.materials().iter().map(|material| material.shader.as_str()).collect();
    assert_eq!(drawables, 8951 + 6752);
    assert!(shaders.contains("Unlit/Color") && shaders.contains("Standard") && shaders.contains("Sprites/Default"));
}
