use sf_physics::math::{Quat, Transform, vec3};
use sf_physics::unity::Object;

pub fn update(above: &Object, target: Quat) -> Quat {
    above.local(&Transform { rotation: target, ..Transform::IDENTITY }, vec3(1.0, 1.0, 1.0)).rotation
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Quat, vec3};
    use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};

    use super::update;
    use crate::answers::{compare, list};
    use crate::dice::Dice;

    fn turn(dice: &mut Dice) -> Quat {
        stored_rotation(from_euler_degrees([dice.roll(360) as f32, dice.roll(360) as f32, dice.roll(360) as f32]))
    }

    #[test]
    fn a_part_of_a_weapon_turns_with_the_aim_as_in_the_game() {
        compare("FollowRotation", |dice, answers| {
            dice.roll(1_000_000);
            let (rotation, position, scale) = (turn(dice), vec3(0.0, 0.0, 0.0), vec3(1.0, 1.0, 1.0));
            let above = Object::world().holding(Local { position, rotation, scale });
            for _ in 0..3 {
                let Quat { x, y, z, w } = update(&above, turn(dice));
                let rounded = [x, y, z, w].map(|part| f64::from(part).mul_add(4096.0, 0.5).floor());
                answers.say(list(rounded.map(|part| part + 0.0)));
            }
        });
    }
}
