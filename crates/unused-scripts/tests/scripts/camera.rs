use sf_unused_scripts::text_examples::camera_controller::{CameraController, CameraModes, Input, Target, Touch};

use crate::answers::{compare, yes};
use crate::dice::Dice;
use crate::library::{Stage, at, number, turn};
use crate::texts::stand;

fn a_finger(dice: &mut Dice) -> Touch {
    let position = [1920, 1080].map(|most| dice.roll(most) as f32);
    let delta_position = [(); 2].map(|()| (dice.roll(41) as i32 - 20) as f32 / 3.0);
    Touch { position, delta_position, has_moved: dice.of(&[true, true, false]) }
}

fn moved(dice: &mut Dice) -> f32 {
    dice.of(&[0.0, 0.005, 0.3, -0.7, 3.3, 90.0, -120.0])
}

fn an_input(dice: &mut Dice) -> Input {
    let holds_shift = dice.chance();
    if holds_shift {
        dice.chance();
    }
    let went_down = ['i', 'f', 's'].into_iter().filter(|_| dice.one_in(9)).collect();
    let mouse_buttons = [(); 3].map(|()| dice.one_in(3));
    let mouse_scroll_wheel = dice.of(&[0.0, 0.0, 0.1, -0.2, 0.005]);
    let mouse = [moved(dice), moved(dice)];
    let touches = dice.some(0, 3, |dice, _| a_finger(dice));
    let under_the_mouse = (!dice.chance()).then(|| Target(dice.roll(2) as usize));
    Input { mouse_scroll_wheel, mouse, mouse_buttons, holds_shift, went_down, touches, under_the_mouse }
}

#[test]
fn the_camera_follows_as_in_the_game() {
    compare("TMPro.Examples.CameraController", |dice, answers| {
        let mut stage = Stage::begin(dice);
        let mut place = stand(dice);
        let mut targets = vec![stand(dice), stand(dice)];
        let mut own = CameraController::default();
        own.camera_target = dice.chance().then_some(Target(0));
        own.camera_mode = [CameraModes::Follow, CameraModes::Isometric, CameraModes::Free][dice.roll(3) as usize];
        own.movement_smoothing = dice.chance();
        own.rotation_smoothing = dice.chance();
        own.movement_smoothing_value = dice.of(&[25.0, 0.0, 3.3]);
        own.move_sensitivity = dice.of(&[2.0, 0.7]);
        let application = own.awake(0, dice.one_in(4));
        let simulates = yes(application.simulate_mouse_with_touches);
        answers.say(format_args!("{} {simulates}", application.target_frame_rate));
        own.start(&mut targets);
        for _ in 0..25 {
            stage.begin_a_frame(dice.of(&[1.0 / 60.0, 0.02, 0.1]), 0.0);
            let input = an_input(dice);
            own.late_update(&mut place, &mut targets, &input, &stage);
            let Target(index) = own.camera_target.expect("there always is one");
            let target = targets[index];
            let name = if index < 2 { format!("target {index}") } else { "Camera Target".to_owned() };
            let (own_place, its_place) =
                ([place, target].map(|own| at(own.position)), [place, target].map(|own| turn(own.rotation)));
            answers.say(format_args!("{} {} {name} {} {}", own_place[0], its_place[0], own_place[1], its_place[1]));
            let numbers = [own.follow_distance, own.elevation_angle, own.orbital_angle].map(number).join(" ");
            answers.say(format_args!("{numbers} {:?} {}", own.camera_mode, yes(own.movement_smoothing)));
        }
    });
}
