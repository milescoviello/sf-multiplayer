use std::sync::Arc;

use sf_characters::{Event, Input};
use sf_game::invented::files;
use sf_game::{Action, Happening, OBSERVATION_FLOATS, OBSERVATION_GROUND_RAYS, TrainingMatch};

fn inputs() -> Vec<[Input; 2]> {
    (0..12)
        .map(|frame| {
            let punch = frame % 2 == 0;
            [
                Input {
                    movement: [0.25 + frame as f32 * 0.05, -0.5],
                    aim: [1.0, 0.25],
                    jump_pressed: frame % 3 == 0,
                    punch_pressed: punch,
                    punch_held: punch,
                    throw_pressed: frame % 5 == 0,
                    block_held: frame % 4 == 0,
                    ..Input::default()
                },
                Input {
                    movement: [-0.75, 0.5 - frame as f32 * 0.03],
                    aim: [-1.0, -0.25],
                    jump_pressed: frame % 4 == 1,
                    punch_pressed: !punch,
                    punch_held: !punch,
                    throw_pressed: frame % 7 == 0,
                    block_held: frame % 5 == 0,
                    ..Input::default()
                },
            ]
        })
        .collect()
}

fn played(seed: i32, inputs: &[[Input; 2]]) -> TrainingMatch {
    let mut played = TrainingMatch::new(Arc::new(files()), seed, 2).expect("a training match");
    for input in inputs {
        played.step(input).expect("inputs match the players");
        played.end_of_frame();
    }
    played
}

#[test]
fn the_same_seed_and_inputs_produce_the_same_bits() {
    let inputs = inputs();
    let first = played(17, &inputs);
    let second = played(17, &inputs);
    assert_eq!(first.fingerprint(), second.fingerprint());
}

#[test]
fn a_copy_continues_and_reset_restores_the_initial_match() {
    let inputs = inputs();
    let mut original = played(23, &inputs[..4]);
    let mut copy = original.clone();
    for input in &inputs[4..] {
        original.step(input).expect("original input");
        copy.step(input).expect("copy input");
        original.end_of_frame();
        copy.end_of_frame();
        assert_eq!(original.fingerprint(), copy.fingerprint());
    }
    original.reset();
    let mut fresh = TrainingMatch::new(Arc::new(files()), 23, 2).expect("a fresh match");
    assert_eq!(original.fingerprint(), fresh.fingerprint());
    for input in &inputs[..6] {
        original.step(input).expect("reset input");
        fresh.step(input).expect("fresh input");
        original.end_of_frame();
        fresh.end_of_frame();
        assert_eq!(original.fingerprint(), fresh.fingerprint());
    }
}

#[test]
fn each_step_advances_exactly_one_physics_step() {
    let files = Arc::new(files());
    let delta = files.pack.physics.step_seconds;
    let mut played = TrainingMatch::new(files, 5, 2).expect("a training match");
    let inputs = [Input::default(), Input::default()];
    for step in 1..=3 {
        played.step(&inputs).expect("one fixed step");
        let expected = f64::from(delta) * step as f64;
        assert!((played.game().clock.fixed_time - expected).abs() < 1e-9);
    }
}

#[test]
fn a_normal_frame_uses_its_supplied_time() {
    let files = Arc::new(files());
    let mut played = TrainingMatch::new(files, 5, 2).expect("a training match");
    let inputs = [Input::default(), Input::default()];
    let seconds = 1.0 / 60.0;
    played.frame(&inputs, seconds).expect("one normal frame");
    assert!((played.game().clock.time - f64::from(seconds)).abs() < 1e-9);
}

#[test]
fn every_player_must_supply_an_input() {
    let mut played = TrainingMatch::new(Arc::new(files()), 5, 2).expect("a training match");
    assert!(played.step(&[]).is_err());
    assert_eq!(played.game().controller_handler.players.len(), 0);
}

#[test]
fn observations_and_fixed_buffer_cover_players_and_ground() {
    let mut played = TrainingMatch::new(Arc::new(files()), 5, 2).expect("a training match");
    played.step(&[Input::default(), Input::default()]).expect("players join");
    let observation = played.observe(0).expect("observation");
    assert_eq!(observation.player_count, 2);
    assert_eq!(observation.projectile_count, 0);
    assert_eq!(observation.map, 0);
    assert!(observation.players[0].is_some());
    assert!(observation.players[1].is_some());
    assert!(observation.players[2].is_none());
    let observed = observation.players[0].unwrap();
    assert_eq!(observed.ground.len(), OBSERVATION_GROUND_RAYS);
    assert_eq!(observed.position, [0.0; 3]);
    let mut output = [0.0; OBSERVATION_FLOATS];
    played.write_observation(0, &mut output).expect("observation buffer");
    assert_eq!(output.len(), OBSERVATION_FLOATS);
    assert_eq!(output[0], 0.0);
    assert_eq!(output[1], 2.0);
    assert_eq!(output[4], 0.0);
    assert_eq!(output[5], observed.health);
    assert!(output[6..9].iter().all(|value| *value == 0.0));
    assert!(played.write_observation(0, &mut output[..10]).is_err());
}

#[test]
fn actions_wait_for_their_queue_delay() {
    let files = Arc::new(files());
    let step = files.pack.physics.step_seconds;
    let mut played = TrainingMatch::new(files, 5, 2).expect("a training match");
    let action = Action {
        input: Input { movement: [1.0, 0.0], ..Input::default() },
        reaction_seconds: step * 2.0,
        max_aim_turn: 90.0,
    };
    let actions = [action, action];
    let mut seen = Vec::new();
    for _ in 0..4 {
        played.act(&actions).expect("queued action");
        seen.push(played.game().controller_handler.players[0].input.movement);
    }
    assert_eq!(seen[0], [0.0; 2]);
    assert_eq!(seen[1], [0.0; 2]);
    assert_eq!(seen[2], [1.0, 0.0]);
    assert_eq!(seen[3], [1.0, 0.0]);
}

#[test]
fn actions_limit_aim_turn_by_angle() {
    let files = Arc::new(files());
    let step = files.pack.physics.step_seconds;
    let mut played = TrainingMatch::new(files, 5, 2).expect("a training match");
    let first =
        Action { input: Input { aim: [1.0, 0.0], ..Input::default() }, reaction_seconds: 0.0, max_aim_turn: 1000.0 };
    played.act(&[first, first]).expect("initial aim");
    let second =
        Action { input: Input { aim: [1.0, -1.0], ..Input::default() }, reaction_seconds: 0.0, max_aim_turn: 90.0 };
    played.act(&[second, second]).expect("limited aim");
    let aim = played.game().controller_handler.players[0].input.aim;
    let angle = aim[1].atan2(aim[0]).abs();
    let maximum = 90.0_f32.to_radians() * step;
    assert!(angle <= maximum + 1e-5, "{angle} > {maximum}");
    let invalid = Action { reaction_seconds: -1.0, ..second };
    assert!(played.act(&[invalid, second]).is_err());
}

#[test]
fn rewards_are_per_player() {
    let mut played = TrainingMatch::new(Arc::new(files()), 5, 2).expect("a training match");
    let inputs = [Input::default(), Input::default()];
    played.step(&inputs).expect("players join");
    played.step(&inputs).expect("second step");
    {
        let game = played.game_mut();
        game.brawl.fighters[0].health_handler.health = 80.0;
        game.brawl.fighters[1].health_handler.health = 70.0;
        game.brawl.fighters[0].stats.kills = 1;
        game.brawl.fighters[0].stats.bullets_hit = 2;
        game.brawl.fighters[0].stats.bullets_missed = 1;
        game.brawl.fighters[0].stats.bullets_shot = 3;
        game.brawl.fighters[0].stats.blocks = 1;
        game.brawl.fighters[0].stats.punches_landed = 2;
        game.brawl.fighters[0].stats.weapons_picked_up = 1;
        game.brawl.fighters[1].stats.deaths = 1;
        game.brawl.fighters[1].stats.falls = 1;
        game.brawl.fighters[1].controller.damager = Some(0);
        game.events = vec![(1, Event::Died)];
        game.happened = vec![Happening::Won { winner: Some(0), text: None, sound: 0 }];
    }
    let reward = played.reward();
    assert_eq!(reward.players.len(), 2);
    assert_eq!(reward.players[0].damage_taken, 20.0);
    assert_eq!(reward.players[0].damage_dealt, 30.0);
    assert_eq!(reward.players[0].kills, 1);
    assert_eq!(reward.players[0].deaths, 0);
    assert_eq!(reward.players[0].bullets_hit, 2);
    assert_eq!(reward.players[0].bullets_missed, 1);
    assert_eq!(reward.players[0].bullets_shot, 3);
    assert_eq!(reward.players[0].blocks, 1);
    assert_eq!(reward.players[0].punches_landed, 2);
    assert_eq!(reward.players[0].weapons_picked_up, 1);
    assert!(!reward.players[0].died);
    assert!(reward.players[0].round_won);
    assert_eq!(reward.players[1].damage_taken, 30.0);
    assert_eq!(reward.players[1].damage_dealt, 0.0);
    assert_eq!(reward.players[1].deaths, 1);
    assert_eq!(reward.players[1].falls, 1);
    assert!(reward.players[1].died);
    assert!(!reward.players[1].round_won);
}

#[test]
fn matches_step_in_parallel_with_independent_actions() {
    let files = Arc::new(files());
    let mut matches = vec![
        TrainingMatch::new(files.clone(), 1, 1).expect("first match"),
        TrainingMatch::new(files, 2, 1).expect("second match"),
    ];
    let action = |movement| Action {
        input: Input { movement: [movement, 0.0], ..Input::default() },
        reaction_seconds: 0.0,
        max_aim_turn: 90.0,
    };
    let actions = vec![vec![action(1.0)], vec![action(-1.0)]];
    let result = TrainingMatch::step_many(&mut matches, &actions, &[0, 0]).expect("parallel matches");
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].0.player_count, 1);
    assert_eq!(result[1].0.player_count, 1);
    assert_eq!(result[0].1.players.len(), 1);
    assert_eq!(result[1].1.players.len(), 1);
}
