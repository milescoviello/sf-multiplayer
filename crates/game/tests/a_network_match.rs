use std::sync::Arc;

use sf_characters::{KILLING_BLOW, Limb, MAP, Report, START, Stance};
use sf_game::invented::files;
use sf_game::{Controls, Game, Happening, MapWrapper};
use sf_physics::math::{Vec3, vec3};

const FRAME: f32 = 1.0 / 60.0;
const OWN: usize = 0;
const OTHER: usize = 1;
const LATE: usize = 2;
const NEXT: u32 = 1;

fn lobby() -> Game {
    let mut game = Game::new(Arc::new(files()), 3).expect("a start scene");
    game.on_scene_started();
    game.spawn_player(OTHER, false, false);
    game.spawn_player(OWN, true, false);
    game
}

fn run(game: &mut Game, frames: usize) -> Vec<Happening> {
    let mut happened = Vec::new();
    for _ in 0..frames {
        game.frame(FRAME, &Controls::default());
        happened.append(&mut game.happened);
    }
    happened
}

fn frames_until(game: &mut Game, wanted: &Happening) -> usize {
    (1..600).find(|_| run(game, 1).contains(wanted)).unwrap_or_else(|| panic!("{wanted:?} never came"))
}

fn fighter(game: &Game, player_id: usize) -> usize {
    game.controller_handler.player_with_id(player_id).expect("a player").fighter
}

fn hip(game: &Game, player_id: usize) -> Vec3 {
    let hip = game.brawl.fighters[fighter(game, player_id)].bodies[Limb::Hip as usize];
    game.stage.scene.bodies[hip].pose().position
}

fn stands_still() -> Report {
    Report { aim: [0.0, 1.0], stick_up: 0.0, movement: 0, stance: Stance::Idle, weapon: None }
}

#[test]
fn players_sit_in_the_order_of_their_seats_and_nobody_joins_by_a_button() {
    let mut game = lobby();
    let ids: Vec<usize> = game.controller_handler.players.iter().map(|player| player.player_id).collect();
    assert_eq!((ids, game.manager.players_alive.len()), (vec![OWN, OTHER], 2));
    let pressed = vec![sf_game::Device::Gamepad(0)];
    game.frame(FRAME, &Controls { pressed, inputs: vec![] });
    assert_eq!(game.controller_handler.players.len(), 2);
    game.remove_client(OTHER);
    assert_eq!((game.controller_handler.players.len(), game.manager.players_alive.len()), (1, 1));
}

#[test]
fn someone_from_elsewhere_hangs_still_until_word_comes_and_then_follows_it() {
    let mut game = lobby();
    let before = hip(&game, OTHER);
    run(&mut game, 30);
    assert_eq!(hip(&game, OTHER), before);
    for _ in 0..90 {
        game.sync_client_state(OTHER, vec3(0.0, 1.0, 6.0), stands_still());
        run(&mut game, 1);
    }
    assert!((hip(&game, OTHER).z - 6.0).abs() < 0.5, "{:?}", hip(&game, OTHER));
}

#[test]
fn a_guest_waits_for_the_host_to_end_a_round_and_to_start_the_next() {
    let mut game = lobby();
    game.sync_client_state(OTHER, vec3(0.0, 1.0, 3.0), stands_still());
    run(&mut game, 60);
    game.sync_client_health(OTHER, KILLING_BLOW, OWN);
    run(&mut game, 60);
    assert!(game.manager.still_in_menu && !game.manager.players_alive.contains(&fighter(&game, OTHER)));
    game.on_map_changed(MapWrapper::of_scene(NEXT), Some(OWN));
    let own = fighter(&game, OWN);
    let is_won =
        |what: &Happening| matches!(*what, Happening::Won { winner, text: Some(_), .. } if winner == Some(own));
    assert!(game.happened.iter().any(is_won));
    assert_eq!((game.crown.crown_barrer, game.manager.last_winner), (Some(own), Some(own)));
    frames_until(&mut game, &Happening::ReadyUp);
    assert!(!game.manager.in_fight && game.time.manager_time == 0.0);
    run(&mut game, 60);
    assert!(!game.manager.in_fight && !game.manager.is_wait_text_shown);
    game.start_count_down();
    assert_eq!(game.happened, [Happening::MapInfoHides, Happening::CountsDown]);
    run(&mut game, 58);
    assert!(!game.manager.in_fight);
    run(&mut game, 3);
    assert!(game.manager.in_fight && game.time.manager_time > 0.99);
    assert_eq!(game.brawl.fighters[own].stats.wins, 1);
    for (player_id, along) in [(OWN, 5.0), (OTHER, -5.0)] {
        assert!((hip(&game, player_id).z - along).abs() < 0.5, "{player_id} at {:?}", hip(&game, player_id));
        assert!(!game.brawl.fighters[fighter(&game, player_id)].info.is_dead);
    }
}

#[test]
fn without_a_word_from_the_host_the_fight_starts_by_itself() {
    let mut game = lobby();
    game.on_map_changed(MapWrapper::of_scene(NEXT), None);
    assert!(game.happened.iter().any(|what| matches!(what, Happening::Won { winner: None, text: None, .. })));
    frames_until(&mut game, &Happening::ReadyUp);
    let waits = frames_until(&mut game, &Happening::CountsDown);
    assert!((205..=215).contains(&waits), "half a second and three more: {waits} frames");
    run(&mut game, 62);
    assert!(game.manager.in_fight);
}

#[test]
fn the_places_come_from_the_host_and_late_comers_fall_into_the_fight() {
    let mut game = lobby();
    game.multiplayer_manager.places = [(OWN, 1), (OTHER, 0)].into();
    game.on_map_changed(MapWrapper::of_scene(NEXT), None);
    frames_until(&mut game, &Happening::CountsDown);
    assert!((hip(&game, OWN).z + 5.0).abs() < 0.5 && (hip(&game, OTHER).z - 5.0).abs() < 0.5);

    let mut late = Game::new(Arc::new(files()), 3).expect("a start scene");
    late.on_scene_started();
    late.manager.last_map_number = MapWrapper::of_scene(NEXT);
    late.spawn_player_dummy(OTHER);
    late.spawn_player(LATE, true, false);
    late.start_match(MapWrapper::of_scene(NEXT), false);
    let happened = run(&mut late, 200);
    assert!(happened.contains(&Happening::MapIsThere { scene: 1 }));
    assert!(hip(&late, LATE).z.abs() < 0.5 && hip(&late, LATE).y > 11.0, "{:?}", hip(&late, LATE));
}

#[test]
fn a_dead_late_comer_stays_away_until_a_round_begins() {
    let mut game = lobby();
    game.manager.last_map_number = MapWrapper::of_scene(NEXT);
    game.spawn_player(LATE, true, true);
    let late = fighter(&game, LATE);
    assert!(game.brawl.fighters[late].info.is_dead && !game.manager.players_alive.contains(&late));
    assert!(hip(&game, LATE).y < -90.0);
    game.on_map_changed(MapWrapper::of_scene(NEXT), None);
    frames_until(&mut game, &Happening::CountsDown);
    assert!(!game.brawl.fighters[late].info.is_dead && game.manager.players_alive.contains(&late));
}

#[test]
fn a_change_of_the_map_during_another_one_replaces_it() {
    for frames_later in [1, 30, 90, 100, 120, 150, 200, 260, 330, 400] {
        let mut game = lobby();
        game.on_map_changed(MapWrapper::of_scene(NEXT), None);
        run(&mut game, frames_later);
        game.on_map_changed(MapWrapper::of_scene(2), None);
        frames_until(&mut game, &Happening::CountsDown);
        run(&mut game, 62);
        assert_eq!(
            (game.manager.last_map_number.scene(), game.manager.in_fight),
            (Some(2), true),
            "after {frames_later} frames"
        );
        assert_eq!(game.brawl.levels.keys().copied().collect::<Vec<_>>(), [MAP, START], "after {frames_later} frames");
        for (player_id, along) in [(OWN, 5.0), (OTHER, -5.0)] {
            let at = hip(&game, player_id);
            assert!((at.z - along).abs() < 0.5 && at.y > 3.0, "{player_id} at {at:?} after {frames_later} frames");
        }
    }
}
