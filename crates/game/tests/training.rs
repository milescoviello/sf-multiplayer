use std::sync::Arc;

use sf_characters::puppet::ground;
use sf_characters::{Event, Input, Limb, Toss};
use sf_game::invented::files;
use sf_maps::{Body, Part};
use sf_game::{
    Action, ActionLimits, Happening, OBSERVATION_FLOATS, OBSERVATION_FLOATS_PER_PLAYER, OBSERVATION_GROUND_RAYS,
    OBSERVATION_PLAYERS, OBSERVATION_PROJECTILES, Reward, TrainingMatch,
};
use sf_physics::math::{Quat, vec3};

fn float_bits<const N: usize>(values: [f32; N]) -> [u32; N] {
    values.map(f32::to_bits)
}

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

fn action(movement: f32) -> Action {
    Action { input: Input { movement: [movement, 0.0], ..Input::default() } }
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
    let mut output = [0.0; OBSERVATION_FLOATS];
    played.write_observation(0, &mut output).expect("observation buffer");
    assert_eq!(output.len(), OBSERVATION_FLOATS);
    assert_eq!(output[0].to_bits(), 0);
    assert_eq!(output[1].to_bits(), 2.0_f32.to_bits());
    assert_eq!(output[2].to_bits(), 0);
    assert_eq!(output[3].to_bits(), 0);
    let game = played.game();
    let controller = &game.controller_handler.players[0];
    let fighter = &game.brawl.fighters[controller.fighter];
    assert_eq!(output[4].to_bits(), (controller.player_id as f32).to_bits());
    assert_eq!(output[5].to_bits(), fighter.health_handler.health.to_bits());
    assert!(output[6..9].iter().all(|value| value.to_bits() == 0));
    let absent_start = 4 + 2 * OBSERVATION_FLOATS_PER_PLAYER;
    assert_eq!(output[absent_start].to_bits(), (-1.0_f32).to_bits());
    assert!(
        output[absent_start + 1..absent_start + OBSERVATION_FLOATS_PER_PLAYER].iter().all(|value| value.to_bits() == 0)
    );
    let ground_start = 4 + 64;
    assert!(
        output[ground_start..ground_start + OBSERVATION_GROUND_RAYS * 6]
            .iter()
            .step_by(6)
            .any(|distance| *distance < 50.0)
    );
    assert!(played.write_observation(0, &mut output[..10]).is_err());
}

#[test]
fn buffer_blocks_have_fixed_offsets() {
    let mut played = TrainingMatch::new(Arc::new(files()), 5, 2).expect("a training match");
    played.step(&[Input::default(), Input::default()]).expect("players join");
    played.game_mut().brawl.fighters[0].take(0);
    played.step(&[Input::default(), Input::default()]).expect("weapon joins");
    {
        let game = played.game_mut();
        game.brawl.fire(&mut game.stage, 0, 0, vec3(1.0, 2.0, 3.0), vec3(0.0, 0.0, 1.0));
        game.brawl.lay(&mut game.stage, 0, vec3(7.0, 8.0, 9.0), Quat::IDENTITY, Toss::Falls);
    }
    let mut output = [0.0; OBSERVATION_FLOATS];
    played.write_observation(0, &mut output).expect("direct buffer");
    let game = played.game();
    let controller = &game.controller_handler.players[0];
    let fighter = &game.brawl.fighters[controller.fighter];
    let hip = fighter.bodies[Limb::Hip as usize];
    let hip_position = game.stage.scene.bodies[hip].center_to_world.position;
    let observer_position = hip_position;
    let volley = &game.brawl.volleys[0];
    let bullet = volley.bullets[0];
    let loose = game.brawl.loose.values().next().expect("a loose weapon");
    let loose_body = &game.stage.scene.bodies[loose.body];
    let held = fighter.held.as_ref().expect("a held weapon");
    let projectile_position = (bullet.at - observer_position).to_array();
    let projectile_velocity = bullet.velocity().to_array();
    let loose_position = (loose_body.center_to_world.position - observer_position).to_array();
    let loose_velocity = loose_body.velocity.to_array();
    let expected_limbs: Vec<f32> = Limb::ALL
        .iter()
        .flat_map(|limb| {
            let body = fighter.bodies[*limb as usize];
            (game.stage.scene.bodies[body].center_to_world.position - hip_position).to_array()
        })
        .collect();
    let player_start = 4;
    let projectile_start = player_start + OBSERVATION_PLAYERS * OBSERVATION_FLOATS_PER_PLAYER;
    let loose_start = projectile_start + OBSERVATION_PROJECTILES * 8;
    assert_eq!(output[2].to_bits(), 1.0_f32.to_bits());
    assert_eq!(output[3].to_bits(), 1.0_f32.to_bits());
    assert_eq!(&output[projectile_start..projectile_start + 3], &projectile_position);
    assert_eq!(&output[projectile_start + 3..projectile_start + 6], &projectile_velocity);
    assert_eq!(output[projectile_start + 6].to_bits(), 1.0_f32.to_bits());
    assert_eq!(output[projectile_start + 7].to_bits(), volley.shooter.map_or(0.0, |shooter| shooter as f32).to_bits());
    assert!(output[projectile_start + 8..projectile_start + 16].iter().all(|value| value.to_bits() == 0));
    assert_eq!(&output[loose_start..loose_start + 3], &loose_position);
    assert_eq!(&output[loose_start + 3..loose_start + 6], &loose_velocity);
    assert_eq!(output[loose_start + 6].to_bits(), (loose.weapon as f32).to_bits());
    assert!(output[loose_start + 7..loose_start + 14].iter().all(|value| value.to_bits() == 0));
    assert_eq!(output[player_start + 61].to_bits(), 1.0_f32.to_bits());
    assert_eq!(output[player_start + 62].to_bits(), (held.weapon as f32).to_bits());
    assert_eq!(output[player_start + 63].to_bits(), (held.bullets_left() as f32).to_bits());
    assert_eq!(&output[player_start + 8..player_start + 50], expected_limbs.as_slice());
    played.game_mut().brawl.volleys[0].shooter = None;
    played.write_observation(0, &mut output).expect("direct buffer without shooter");
    assert_eq!(output[projectile_start + 6].to_bits(), 0);
    assert_eq!(output[projectile_start + 7].to_bits(), 0);
    assert_eq!(&output[loose_start..loose_start + 3], &loose_position);
    assert_eq!(&output[loose_start + 3..loose_start + 6], &loose_velocity);
}

#[test]
fn actions_wait_for_their_queue_delay() {
    let files = Arc::new(files());
    let step = files.pack.physics.step_seconds;
    let limits =
        [ActionLimits { reaction_seconds: step * 2.0, max_aim_turn_degrees_per_second: 90.0 }, ActionLimits::default()];
    let mut played = TrainingMatch::new_with_limits(files.clone(), 5, 2, &limits).expect("a training match");
    let actions = [action(1.0), action(1.0)];
    let mut seen = Vec::new();
    for _ in 0..4 {
        played.act(&actions).expect("queued action");
        seen.push(played.game().controller_handler.players[0].input.movement);
    }
    assert_eq!(float_bits(seen[0]), [0; 2]);
    assert_eq!(float_bits(seen[1]), [0; 2]);
    assert_eq!(float_bits(seen[2]), [1.0_f32.to_bits(), 0]);
    assert_eq!(float_bits(seen[3]), [1.0_f32.to_bits(), 0]);
}

#[test]
fn actions_limit_aim_turn_by_angle() {
    let files = Arc::new(files());
    let step = files.pack.physics.step_seconds;
    let limits =
        [ActionLimits { reaction_seconds: 0.0, max_aim_turn_degrees_per_second: 90.0 }, ActionLimits::default()];
    let mut played = TrainingMatch::new_with_limits(files.clone(), 5, 2, &limits).expect("a training match");
    let first = Action { input: Input { aim: [1.0, 0.0], ..Input::default() } };
    played.act(&[first, first]).expect("initial aim");
    let second = Action { input: Input { aim: [1.0, -1.0], ..Input::default() } };
    played.act(&[second, second]).expect("limited aim");
    let aim = played.game().controller_handler.players[0].input.aim;
    let angle = aim[1].atan2(aim[0]).abs();
    let maximum = 90.0_f32.to_radians() * step;
    assert!(angle <= maximum + 1e-5, "{angle} > {maximum}");
    let invalid =
        [ActionLimits { reaction_seconds: -1.0, max_aim_turn_degrees_per_second: 90.0 }, ActionLimits::default()];
    assert!(TrainingMatch::new_with_limits(files, 5, 2, &invalid).is_err());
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
    assert_eq!(reward.players[0].damage_taken.to_bits(), 20.0_f32.to_bits());
    assert_eq!(reward.players[0].damage_dealt.to_bits(), 30.0_f32.to_bits());
    assert_eq!(reward.players[0].kills, 1);
    assert_eq!(reward.players[0].deaths, 0);
    assert_eq!(reward.players[0].bullets_hit, 2);
    assert_eq!(reward.players[0].bullets_missed, 1);
    assert_eq!(reward.players[0].bullets_shot, 3);
    assert_eq!(reward.players[0].blocks, 1);
    assert_eq!(reward.players[0].punches_landed, 2);
    assert_eq!(reward.players[0].weapons_picked_up, 1);
    assert!(reward.players[0].round_won);
    assert_eq!(reward.players[1].damage_taken.to_bits(), 30.0_f32.to_bits());
    assert_eq!(reward.players[1].damage_dealt.to_bits(), 0);
    assert_eq!(reward.players[1].deaths, 1);
    assert_eq!(reward.players[1].falls, 1);
    assert!(reward.players[1].deaths > 0);
    assert!(!reward.players[1].round_won);
}

#[test]
fn matches_step_in_parallel_with_independent_actions() {
    let files = Arc::new(files());
    let mut matches = vec![
        TrainingMatch::new(files.clone(), 1, 1).expect("first match"),
        TrainingMatch::new(files, 2, 1).expect("second match"),
    ];
    let actions = vec![vec![action(1.0)], vec![action(-1.0)]];
    let observer_ids = [0];
    let mut observations = vec![0.0; 2 * OBSERVATION_FLOATS];
    let mut rewards: [Reward; 2] = std::array::from_fn(|_| Reward::default());
    TrainingMatch::step_many(&mut matches, &actions, &observer_ids, &mut observations, &mut rewards)
        .expect("parallel matches");
    for (index, match_) in matches.iter_mut().enumerate() {
        let start = index * OBSERVATION_FLOATS;
        assert_eq!(observations[start + 1].to_bits(), 1.0_f32.to_bits());
        let mut expected = [0.0; OBSERVATION_FLOATS];
        match_.write_observation(0, &mut expected).expect("individual observation");
        assert!(
            observations[start..start + OBSERVATION_FLOATS]
                .iter()
                .zip(expected)
                .all(|(actual, expected)| actual.to_bits() == expected.to_bits())
        );
    }
    assert_eq!(rewards[0].players.len(), 1);
    assert_eq!(rewards[1].players.len(), 1);
}

#[test]
fn ground_cache_reuses_views_and_tracks_geometry() {
    let mut played = TrainingMatch::new(Arc::new(files()), 5, 2).expect("a training match");
    played.step(&[Input::default(), Input::default()]).expect("players join");
    let mut first = [0.0; OBSERVATION_FLOATS];
    played.write_observation(0, &mut first).expect("first observation");
    let mut second = [0.0; OBSERVATION_FLOATS];
    played.write_observation(0, &mut second).expect("second observation");
    assert_eq!(first.map(f32::to_bits), second.map(f32::to_bits));
    let mut tree = ground([0.0, -0.5, 0.0], [4.0, 1.0, 60.0]);
    let (drag, angular_drag, gravity, kinematic, is_smoothed) = (0.0, 0.05, false, false, false);
    tree.nodes[0].parts.push(Part::Body(Body {
        file_order: 0,
        mass: 50.0,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        constraints: 0,
    }));
    let body = played.game_mut().stage.add(&tree, None)[0].expect("a map body");
    played.game_mut().stage.scene.bodies[body].center_to_world.position.y += 5.0;
    played.game_mut().stage.scene.body_was_placed(body);
    played.write_observation(0, &mut second).expect("observation after geometry change");
    assert_ne!(first.map(f32::to_bits), second.map(f32::to_bits));
}
