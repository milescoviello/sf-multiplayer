use sf_physics::math::{Quat, Vec3, vec3};
use sf_stage::{PhysicsAnimation, Surroundings};

use crate::code_animation::curve;
use crate::dice::Dice;
use crate::level_selection::start;
use crate::{Answers, compare, yes};

fn way(dice: &mut Dice, parts: &[f32]) -> Vec3 {
    vec3(dice.of(parts), dice.of(parts), dice.of(parts))
}

pub fn tell(answers: &mut Answers, own: &mut PhysicsAnimation) {
    const ACCELERATION: u8 = 5;
    for push in own.take_accelerations() {
        let push = push.to_array().map(|part| format!("{:08x}", part.to_bits())).join(" ");
        answers.say(format_args!("pushes {push} {ACCELERATION}"));
    }
}

#[test]
fn a_body_is_pushed_along_a_curve_as_in_the_game() {
    compare("PhysicsAnimation", |dice, answers| {
        start(dice);
        let world_direction = way(dice, &[0.0, 0.0, 0.3, -1.0]);
        let local_direction = way(dice, &[0.0, 0.0, 0.7]);
        let place = way(dice, &[0.0, 1.0, -2.3]);
        let target = dice.chance().then(|| way(dice, &[0.0, 1.2, 5.0]));
        let around = Surroundings { place, rotation: Quat::IDENTITY, target };
        let curve = curve(dice);
        let (duration, force) = (dice.of(&[0.05, 0.1, 0.3]), dice.of(&[1.0, 250.0]));
        let mut own = PhysicsAnimation::new(curve, duration, force);
        (own.world_direction, own.local_direction) = (world_direction, local_direction);
        (own.keep_going, own.play_on_awake) = (dice.chance(), dice.chance());
        own.cap = dice.of(&[0.5, 1.0, 3.0]);
        for frame in 0..30 {
            own.begin_a_frame(dice.of(&[1.0, 2.0, 3.0]) / 64.0);
            if frame == 0 {
                own.start(&around);
            }
            if dice.one_in(6) {
                own.play(&around);
            }
            if dice.one_in(9) {
                own.stop();
            }
            own.update(&around);
            own.go_on(&around);
            tell(answers, &mut own);
            answers.say(yes(own.is_done()));
        }
    });
}
