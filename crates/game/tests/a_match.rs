use std::sync::Arc;

use sf_characters::{Input, Limb, MAP, MovementAbility, START, SetMovementAbility, ValueCurve};
use sf_game::invented::{BLOCKERS, BOX, DOOR, EDGE, LID, ROOM, files};
use sf_game::{ConnectionErrorType, Controls, Device, Game, Happening, MapWrapper, OnScreen, Script, WeaponsSpawn};
use sf_maps::{Curve, Key};
use sf_physics::math::Vec3;
use sf_physics::unity::Local;

const FRAME: f32 = 1.0 / 60.0;
const FIRST: Device = Device::Keyboard;
const SECOND: Device = Device::Gamepad(0);

fn game() -> Game {
    Game::new(Arc::new(files()), 3).expect("a start scene")
}

fn press(devices: &[Device]) -> Controls {
    Controls { pressed: devices.to_vec(), inputs: vec![] }
}

fn run(game: &mut Game, frames: usize) -> Vec<Happening> {
    let mut happened = Vec::new();
    for _ in 0..frames {
        game.frame(FRAME, &Controls::default());
        happened.append(&mut game.happened);
    }
    happened
}

fn with_two_players() -> Game {
    let mut game = game();
    game.frame(FRAME, &press(&[FIRST, SECOND]));
    run(&mut game, 120);
    game
}

fn place(game: &Game, player: usize, limb: Limb) -> Vec3 {
    game.stage.scene.bodies[game.brawl.fighters[player].bodies[limb as usize]].pose().position
}

#[test]
fn whoever_presses_a_button_joins_once_and_only_four_fit() {
    let mut game = game();
    let devices: Vec<Device> = std::iter::once(FIRST).chain((0..5).map(Device::Gamepad)).collect();
    game.frame(FRAME, &press(&[FIRST, FIRST]));
    assert_eq!(game.controller_handler.players.len(), 1);
    game.frame(FRAME, &press(&devices));
    let ids: Vec<usize> = game.controller_handler.players.iter().map(|player| player.player_id).collect();
    assert_eq!((ids, game.manager.players_alive.len()), (vec![0, 1, 2, 3], 4));
    game.detach_device(FIRST);
    assert_eq!((game.controller_handler.players.len(), game.manager.players_alive.len()), (3, 3));
    game.frame(FRAME, &press(&[FIRST]));
    assert_eq!(game.controller_handler.players[3].player_id, 0);
}

#[test]
fn the_last_one_standing_in_the_room_wins_and_the_first_map_slides_in() {
    let mut game = with_two_players();
    game.hurt(0, 500.0, Some(1));
    assert_eq!(game.happened.iter().filter(|what| matches!(what, Happening::Won { winner: Some(1), .. })).count(), 1);
    assert!(!game.manager.in_fight && game.manager.still_in_menu && game.time.manager_time < 1.0);
    let happened = run(&mut game, 85);
    assert!(happened.is_empty() && game.time.time_scale < 0.02, "time slows down first");
    assert_eq!(
        run(&mut game, 30),
        [
            Happening::WhatGoesWithTheLevelShrinks,
            Happening::MapSizeChanges { scale: 1.0 },
            Happening::MapIsThere { scene: 1 },
            Happening::OldMapLeaves,
            Happening::MapInfoChanges { map: MapWrapper::of_scene(1) }
        ]
    );
    assert!(!game.manager.still_in_menu && !game.brawl.levels[&START].tree.nodes[ROOM as usize].active);
    assert!(game.brawl.levels[&START].tree.nodes[EDGE as usize].active, "the edges come with the first fight");
    assert_eq!(run(&mut game, 45), [Happening::MapComes]);
    run(&mut game, 70);
    assert!(game.manager.in_fight && !game.brawl.fighters[0].info.is_dead);
    assert_eq!((game.manager.last_map_number.scene(), game.manager.players_alive.len()), (Some(1), 2));
    for (player, along) in [(0, 5.0), (1, -5.0)] {
        assert!((place(&game, player, Limb::Hip).z - along).abs() < 0.5);
    }
    let stats: Vec<_> =
        game.controller_handler.players.iter().map(|player| game.brawl.fighters[player.fighter].stats).collect();
    assert_eq!([stats[0].deaths, stats[1].kills, stats[1].wins, stats[0].suicides], [1, 1, 1, 0]);
    assert_eq!(game.crown.crown_barrer, Some(1));
}

#[test]
fn the_next_map_replaces_the_last_one_and_only_one_death_counts_in_a_step() {
    let mut game = with_two_players();
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 300);
    assert!(game.manager.in_fight);
    game.hurt(1, 500.0, Some(0));
    game.hurt(0, 500.0, Some(1));
    assert!(game.brawl.fighters[1].info.is_dead && !game.brawl.fighters[0].info.is_dead);
    let mut frames_with_both_maps = 0;
    for _ in 0..300 {
        run(&mut game, 1);
        let old = game.brawl.levels.keys().find(|level| ![MAP, START].contains(level)).copied();
        assert_eq!(game.map_that_leaves().filter(|_| old.is_some()), old, "the old map is there until it is unloaded");
        frames_with_both_maps += usize::from(old.is_some());
    }
    assert!(frames_with_both_maps > 60, "it slides for a second");
    assert_eq!((game.manager.last_map_number.scene(), game.manager.in_fight), (Some(2), true));
    let maps: Vec<u64> = game.brawl.levels.keys().copied().collect();
    assert_eq!(maps, [MAP, START]);
    assert!(game.brawl.levels[&MAP].tree.nodes[0].position[2].abs() < 1e-6, "the map stands in the middle");
}

#[test]
fn weapons_fall_as_often_as_the_option_says() {
    let mut game = with_two_players();
    game.options.weapons_spawn = WeaponsSpawn::NEVER;
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 700);
    assert!(game.manager.in_fight && game.brawl.loose.is_empty());
    game.options.weapons_spawn = WeaponsSpawn::OFTEN;
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 235);
    assert!(game.manager.in_fight && game.brawl.loose.is_empty());
    run(&mut game, 120);
    assert!(!game.brawl.loose.is_empty());
}

#[test]
fn a_weapon_that_lies_around_shrinks_for_a_second_when_the_map_changes() {
    let mut game = with_two_players();
    game.options.weapons_spawn = WeaponsSpawn::OFTEN;
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 355);
    assert!(!game.brawl.loose.is_empty());
    game.hurt(0, 500.0, Some(1));
    assert!((0..200).any(|_| run(&mut game, 1).contains(&Happening::MapSizeChanges { scale: 1.0 })));
    run(&mut game, 60);
    assert!(!game.brawl.loose.is_empty());
    run(&mut game, 2);
    assert!(game.brawl.loose.is_empty());
}

#[test]
fn a_shake_waits_for_the_next_step() {
    let mut game = with_two_players();
    game.brawl.shakes.push(Vec3::ZERO);
    for (seconds, waiting) in [(0.0, 1), (FRAME * 2.0, 0)] {
        game.frame(seconds, &Controls::default());
        assert_eq!(game.brawl.shakes.len(), waiting);
    }
}

#[test]
fn the_door_opens_when_everyone_stands_at_it() {
    let mut game = with_two_players();
    let height = |game: &Game| game.brawl.levels[&START].place_of(DOOR as usize).position.y;
    assert_eq!((game.online_room.players_close_enough, game.online_room.players_alive), (0, 2));
    assert!((height(&game) - 1.0).abs() < 1e-3);
    for player in 0..2 {
        let away = Vec3 { x: 0.0, y: 0.0, z: -12.5 - place(&game, player, Limb::Torso).z };
        game.brawl.fighters[player].shift(&mut game.stage.scene, away);
    }
    run(&mut game, 90);
    assert_eq!(game.online_room.players_close_enough, 2);
    assert!(height(&game) > 3.0, "it opened to {}", height(&game));
}

#[test]
fn a_box_of_the_online_side_closes_once_everyone_is_in_it_for_half_a_second() {
    let mut game = with_two_players();
    let blocks = |game: &Game| game.brawl.levels[&START].is_active(BLOCKERS as usize);
    let into_the_box = |game: &mut Game, player: usize| {
        let away = Vec3 { x: 0.0, y: BOX[1], z: BOX[2] } - place(game, player, Limb::Torso);
        game.brawl.fighters[player].move_the_root_by(&game.brawl.anatomy, &mut game.stage, Vec3 { x: 0.0, ..away });
    };
    into_the_box(&mut game, 0);
    let error = ConnectionErrorType::SteamNotInit;
    let no_steam = Happening::OnScreen(OnScreen::LoadsThenFails { error, extra: String::new() });
    assert!(!run(&mut game, 45).contains(&no_steam) && !blocks(&game));
    let lid = |game: &Game| game.brawl.levels[&START].place_of(LID as usize).position.y;
    let open = lid(&game);
    assert_eq!(game.particles_that_play_in_the_room().count(), 0);
    let mut closed_in = None;
    for frame in 1..=45 {
        (0..2).for_each(|player| into_the_box(&mut game, player));
        if run(&mut game, 1).contains(&no_steam) {
            closed_in = closed_in.or(Some(frame));
        }
    }
    assert!(matches!(closed_in, Some(30 | 31)), "{closed_in:?}");
    assert!(blocks(&game));
    run(&mut game, 60);
    assert!(lid(&game) < open - 0.9, "from {open} to {}", lid(&game));
    assert_eq!(game.particles_that_play_in_the_room().count(), 1);
}

#[test]
fn the_hip_comes_back_into_the_plane_and_its_collider_gets_its_place_there() {
    let mut game = with_two_players();
    let hip = game.brawl.fighters[0].bodies[Limb::Hip as usize];
    let node = game.brawl.anatomy.tree.nodes[game.brawl.anatomy.nodes[Limb::Hip as usize]].clone();
    let shape = game.stage.scene.shapes_of(hip)[0];
    let mut moved_colliders = 0;
    for _ in 0..40 {
        let by = Vec3 { x: 0.002, y: 0.37, z: 0.71 };
        game.brawl.fighters[0].move_the_root_by(&game.brawl.anatomy, &mut game.stage, by);
        let off_the_plane = game.stage.scene.shapes[shape].place;
        game.brawl.late_update(&mut game.stage);
        let kept = game.stage.scene.shapes[shape].place;
        let own = Local { scale: Vec3::from_array(node.scale), ..game.stage.scene.local_of_the_object(hip) };
        let object = game.stage.scene.parents[&hip].holding(own);
        game.stage.place_colliders(hip, &node, &object);
        assert_eq!((object.place().position.x, kept), (0.0, game.stage.scene.shapes[shape].place));
        moved_colliders += usize::from(kept != off_the_plane);
    }
    assert!(moved_colliders > 0);
}

#[test]
fn a_player_whose_root_moves_keeps_its_shape_and_its_speed() {
    const BY: Vec3 = Vec3 { x: 0.0, y: 2.0, z: 5.0 };
    let mut game = with_two_players();
    let of = |game: &Game| {
        let bodies = &game.brawl.fighters[0].bodies;
        let own = |limb: Limb| (place(game, 0, limb), game.stage.scene.bodies[bodies[limb as usize]].velocity);
        Limb::ALL.map(own)
    };
    let before = of(&game);
    game.brawl.fighters[0].move_the_root_by(&game.brawl.anatomy, &mut game.stage, BY);
    for ((place, speed), (from, before)) in of(&game).into_iter().zip(before) {
        assert!((place - from - BY).magnitude() < 1e-5 && speed == before);
    }
}

#[test]
fn time_stands_still_while_the_game_is_paused() {
    let mut game = with_two_players();
    (game.time.pause_time, game.is_paused) = (0.0, true);
    run(&mut game, 2);
    let before = place(&game, 0, Limb::Head);
    let input = Input { movement: [1.0, 0.0], jump_pressed: true, ..Input::default() };
    for _ in 0..30 {
        game.frame(FRAME, &Controls { pressed: vec![], inputs: vec![(FIRST, input)] });
    }
    assert_eq!(place(&game, 0, Limb::Head), before);
}

#[test]
fn a_script_plays_a_match_and_refuses_what_no_player_can_do() {
    let lines =
        "match\nat 1 0 press throw\nat 3 1 press throw\nat 100 0 hurt 500 1\nat 60 1 move 1 0\nat 90 1 move 0 0";
    let mut script = Script::read(lines).expect("a script");
    let mut game = game();
    let mut walked = 0.0;
    for frame in 1..=100 {
        script.step(&mut game).expect("a script without a recording never ends");
        script.end_the_frame(&mut game);
        let has_joined = game.controller_handler.players.len();
        assert_eq!(has_joined, usize::from(frame > 1) + usize::from(frame > 3), "frame {frame}");
        if frame == 60 {
            walked = place(&game, 1, Limb::Hip).z;
        }
    }
    assert!((place(&game, 1, Limb::Hip).z - walked).abs() > 1.0);
    assert!(game.brawl.fighters[0].info.is_dead && game.crown.crown_barrer == Some(1));
    assert!(Script::read("at 5 0 dance").is_err());
}

#[test]
fn who_is_hit_turns_red_with_the_next_frame_for_a_tenth_of_a_second() {
    let mut game = with_two_players();
    game.brawl.fighters[0].health_handler.since_damage = 5.0;
    let is_red = |game: &Game| game.brawl.fighters[0].set_color_when_damaged.is_red;
    game.hurt(0, 10.0, None);
    assert!(!is_red(&game));
    run(&mut game, 1);
    assert!(is_red(&game));
    run(&mut game, 7);
    assert!(!is_red(&game));
}

#[test]
fn a_new_boss_wakes_the_dead_and_is_a_player_again_on_the_next_map() {
    let mut game = game();
    game.frame(FRAME, &press(&[FIRST, SECOND, Device::Gamepad(1)]));
    run(&mut game, 120);
    game.hurt(1, 500.0, None);
    assert_eq!(game.manager.players_alive, [0, 2]);
    let flies = MovementAbility { can_fly: true, fly_speed: 0.4, max_hp: 250.0, show_hp_bar: true };
    game.brawl.fighters[0].movement_ability.abilities = vec![flies];
    SetMovementAbility::set_ability(&mut game.brawl, 0, 0);
    run(&mut game, 1);
    assert_eq!((game.manager.players_alive.len(), game.brawl.fighters[1].info.is_dead), (3, false));
    let boss = &game.brawl.fighters[0];
    assert_eq!((boss.controller.can_fly, boss.health_handler.boss_health_z), (true, 750.0));
    run(&mut game, 60);
    game.hurt(1, 500.0, None);
    game.hurt(2, 500.0, Some(0));
    run(&mut game, 400);
    let boss = &game.brawl.fighters[0];
    assert!(game.manager.in_fight && !boss.controller.can_fly && boss.movement_ability.ability.is_none());
    assert_eq!(boss.health_handler.boss_health_z, 100.0);
}

#[test]
fn the_wings_of_a_boss_beat_once_more_in_the_frame_that_takes_them_off() {
    let mut game = with_two_players();
    let flies = MovementAbility { can_fly: true, fly_speed: 0.4, max_hp: 250.0, show_hp_bar: true };
    let key = |at: f32| Key { time: at, value: at, slope_in: 1.0, slope_out: 1.0 };
    let animation = Curve { keys: vec![key(0.0), key(1.0)] };
    let rises = ValueCurve { animation, duration: 100.0, wait_duration: 0.0 };
    let boss = &mut game.brawl.fighters[0].movement_ability;
    (boss.abilities, boss.wings.value_animation.curves) = (vec![flies], vec![rises; 3]);
    SetMovementAbility::set_ability(&mut game.brawl, 0, 0);
    run(&mut game, 60);
    game.hurt(1, 500.0, Some(0));
    let beat = |game: &Game| game.brawl.fighters[0].movement_ability.wings.wobble.input_velocity;
    let mut before = beat(&game);
    for _ in 0..200 {
        if game.brawl.fighters[0].movement_ability.ability.is_none() {
            break;
        }
        before = beat(&game);
        run(&mut game, 1);
    }
    assert!(game.brawl.fighters[0].movement_ability.ability.is_none());
    assert!(before > 0.0 && beat(&game) > before, "{before} {}", beat(&game));
    before = beat(&game);
    run(&mut game, 1);
    assert_eq!(before.to_bits(), beat(&game).to_bits());
}

#[test]
fn a_button_pressed_in_the_frame_that_leaves_the_room_still_counts() {
    let mut game = with_two_players();
    game.hurt(0, 500.0, Some(1));
    let mut before = game.clone();
    while game.manager.still_in_menu {
        before = game.clone();
        run(&mut game, 1);
    }
    let punch = Input { punch_pressed: true, ..Input::default() };
    let counter_after = |mut game: Game, input: Input| {
        game.frame(FRAME, &Controls { pressed: vec![], inputs: vec![(SECOND, input)] });
        game.brawl.fighters[1].fighting.counter
    };
    assert_eq!(counter_after(before.clone(), punch), 0.0);
    assert!(counter_after(before, Input::default()) > 0.0 && counter_after(game, punch) > 0.0);
}

#[test]
fn a_button_pressed_while_a_map_loads_is_lost() {
    let mut game = with_two_players();
    game.hurt(0, 500.0, Some(1));
    let is_there = |happening: &Happening| matches!(happening, Happening::MapIsThere { .. });
    let mut before = (Box::new(game.clone()), Box::new(game.clone()));
    while !run(&mut game, 1).iter().any(is_there) {
        before = (before.1, Box::new(game.clone()));
    }
    let punch = Input { punch_pressed: true, ..Input::default() };
    let controls = Controls { pressed: vec![Device::Gamepad(1)], inputs: vec![(SECOND, punch)] };
    let punched_and_joined = [before.0, before.1].map(|mut game| {
        game.frame(FRAME, &controls);
        (game.brawl.fighters[1].fighting.counter == 0.0, game.controller_handler.players.len())
    });
    assert_eq!(punched_and_joined, [(true, 3), (false, 2)]);
}

#[test]
fn the_win_texts_change_when_someone_joins_and_not_in_every_frame() {
    let mut game = with_two_players();
    let change = Happening::OnScreen(OnScreen::WinTextsChange);
    assert!(!run(&mut game, 5).contains(&change));
    game.frame(FRAME, &press(&[Device::Gamepad(3)]));
    assert_eq!(game.happened.iter().filter(|what| **what == change).count(), 1);
}

#[test]
fn a_large_map_is_seen_whole_and_ends_farther_away() {
    let mut files = files();
    files.pack.maps[0].map_size = Some(20.0);
    let mut game = Game::new(Arc::new(files), 3).expect("a start scene");
    game.frame(FRAME, &press(&[FIRST, SECOND]));
    run(&mut game, 120);
    assert!((game.camera.zoom() - 1.0).abs() < 1e-3, "the room has the usual size");
    game.hurt(0, 500.0, Some(1));
    let happened = run(&mut game, 300);
    assert!(happened.contains(&Happening::MapSizeChanges { scale: 2.0 }));
    assert_eq!(game.brawl.levels[&START].tree.nodes[EDGE as usize].scale, [1.0, 2.0, 2.0]);
    assert!((game.camera.zoom() - 2.0).abs() < 1e-3 && game.manager.last_applied_scale > 1.9);
}
