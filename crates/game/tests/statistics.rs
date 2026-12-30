use std::sync::Arc;

use sf_characters::MAP;
use sf_game::invented::{STATISTICS, files};
use sf_game::{Controls, Device, Game, MapWrapper};

const FRAME: f32 = 1.0 / 60.0;

fn frame(game: &mut Game) {
    game.frame(FRAME, &Controls::default());
}

fn on_the_statistics_level() -> Game {
    let mut game = Game::new(Arc::new(files()), 3).expect("a start scene");
    let pressed = vec![Device::Keyboard, Device::Gamepad(0)];
    game.frame(FRAME, &Controls { pressed, inputs: vec![] });
    game.start_match(MapWrapper::of_scene(STATISTICS), true);
    while !game.manager.in_fight {
        frame(&mut game);
    }
    assert_eq!(game.manager.last_map_number.scene(), Some(STATISTICS));
    game
}

fn next_text(game: &mut Game) -> String {
    let text = |game: &Game| game.stat_level.as_ref().map(|level| level.text.clone()).unwrap_or_default();
    while !text(game).is_empty() {
        frame(game);
    }
    let mut longest = String::new();
    for _ in 0..900 {
        frame(game);
        let now = text(game);
        if now.len() < longest.len() {
            break;
        }
        longest = now;
    }
    longest
}

#[test]
fn the_statistics_name_who_did_the_most_and_who_the_least() {
    let mut game = on_the_statistics_level();
    let [first, second] = [0, 1].map(|index| game.controller_handler.players[index].fighter);
    let fighters = &mut game.brawl.fighters;
    (fighters[first].stats.kills, fighters[second].stats.kills) = (7, 2);
    fighters[second].stats.falls = 3;
    let texts = [(); 4].map(|()| next_text(&mut game));
    let expected =
        ["ONE CheckForBestKiller 7", "TWO CheckForWorstKiller 2", "TWO CheckForFallOut 3", "ONE CheckForBulletHits 0"];
    assert_eq!(texts, expected);
}

#[test]
fn a_line_types_itself_stays_and_is_erased_letter_by_letter() {
    let mut game = on_the_statistics_level();
    while game.stat_level.is_none() {
        frame(&mut game);
    }
    let mut lengths = Vec::new();
    for _ in 0..460 {
        frame(&mut game);
        lengths.push(game.stat_level.as_ref().map_or(0, |level| level.text.len()));
    }
    let whole = "ONE CheckForBestKiller 0".len();
    let frames_with = |wanted: usize| lengths.iter().filter(|length| **length == wanted).count();
    assert!((56..=62).contains(&lengths.iter().take_while(|length| **length == 0).count()));
    assert_eq!(lengths.iter().max(), Some(&whole));
    assert!((120..=126).contains(&frames_with(whole)), "it stays for two seconds: {}", frames_with(whole));
    assert_eq!(frames_with(5), 3 + 2, "a letter comes in every third frame and goes in every second");
    assert_eq!(lengths.last(), Some(&0));
}

#[test]
fn the_text_goes_with_the_map() {
    let mut game = on_the_statistics_level();
    next_text(&mut game);
    assert!(game.stat_level.is_some());
    game.start_match(MapWrapper::of_scene(1), true);
    while !game.manager.in_fight {
        frame(&mut game);
    }
    assert!(game.stat_level.is_none() && game.brawl.levels.contains_key(&MAP));
}
