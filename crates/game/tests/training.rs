use std::sync::Arc;

use sf_characters::Input;
use sf_game::TrainingMatch;
use sf_game::invented::files;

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
