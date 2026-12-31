use sf_maps::{Curve, Key};
use sf_physics::math::{Vec3, vec3};
use sf_unused_scripts::dynamic_cam::{DynamicCam, Hip};

use crate::answers::compare;
use crate::dice::Dice;

fn curve(dice: &mut Dice) -> Curve {
    let pauses = dice.some(1, 3, |dice, _| dice.of(&[0.25, 0.5]));
    let mut times = vec![0.0];
    for pause in pauses {
        times.push(times[times.len() - 1] + pause);
    }
    let mut key = |time| {
        let value = dice.of(&[-2.0, -0.5, 0.0, 0.3, 1.0, 1.7]);
        Key { time, value, slope_in: f32::INFINITY, slope_out: f32::INFINITY }
    };
    Curve { keys: times.into_iter().map(&mut key).collect() }
}

pub fn somewhere(dice: &mut Dice) -> Vec3 {
    let x = dice.roll(9) as f32 - 4.0;
    let y = f64::from(dice.roll(9) as f32 / 7.0) * 9.0;
    let z = f64::from(dice.roll(9) as f32 / 3.0) * 5.0 - 7.0;
    vec3(x, y as f32, z as f32)
}

pub fn bits(numbers: impl IntoIterator<Item = f32>) -> String {
    let bits = |number: f32| if number.is_nan() { "NaN".into() } else { format!("{:08x}", number.to_bits()) };
    numbers.into_iter().map(bits).collect::<Vec<_>>().join(",")
}

#[test]
fn the_camera_follows_the_fighters_as_in_the_game() {
    compare("DynamicCam", |dice, answers| {
        dice.roll(1_000_000);
        let camera_allowed_movement = curve(dice);
        let position = somewhere(dice);
        let orthographic_size = 5.0 + dice.roll(9) as f32 / 2.0;
        let mut own = DynamicCam { camera_allowed_movement, orthographic_size, position };
        let mut hips = dice.some(1, 4, |_, _| Hip { position: Vec3::ZERO, camera_importance: 1.0 });
        for hip in &mut hips {
            hip.position = somewhere(dice);
        }
        for _ in 0..20 {
            let seconds = dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.3, 0.7]);
            let in_fight = !dice.one_in(4);
            for hip in &mut hips {
                if dice.chance() {
                    hip.position = somewhere(dice);
                }
                let less = dice.roll(9) as f32 / 8.0;
                hip.camera_importance = dice.of(&[1.0, 1.0, less]);
            }
            let hips: Vec<Hip> = hips.iter().rev().copied().collect();
            if dice.chance() {
                own.update(&hips, in_fight, seconds);
            } else {
                own.fixed_update(&hips, in_fight, seconds);
            }
            answers.say(format_args!("{} {}", bits([own.orthographic_size]), bits(own.position.to_array())));
        }
    });
}
