use sf_physics::math::{Vec3, vec3};
use sf_physics::script::angle_degrees;

pub struct FootDust;

impl FootDust {
    pub fn on_collision_enter(normal: Vec3, is_of_a_controller: bool) -> bool {
        const STEEPEST: f32 = 70.0;
        const UP: Vec3 = vec3(0.0, 1.0, 0.0);
        !is_of_a_controller && angle_degrees(UP, normal) <= STEEPEST
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Vec3, vec3};

    use super::FootDust;
    use crate::answers::compare;
    use crate::dice::Dice;

    fn spot(dice: &mut Dice) -> Vec3 {
        let y = (dice.roll(33) as f32 - 16.0) / 8.0;
        vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
    }

    fn words(value: Vec3) -> String {
        value.to_array().map(|part| format!("{:08x}", (part + 0.0).to_bits())).join(",")
    }

    #[test]
    fn a_foot_that_meets_the_ground_raises_dust_as_in_the_game() {
        const ITSELF: u32 = 0;
        const SOMEBODY: u32 = 1;
        compare("FootDust", |dice, told| {
            dice.roll(1_000_000);
            for _ in 0..12 {
                let what = dice.roll(4);
                let normal = spot(dice);
                let point = spot(dice);
                if FootDust::on_collision_enter(normal, what == ITSELF || what == SOMEBODY) {
                    told.say("plays dust");
                    told.say(words(point));
                }
            }
        });
    }
}
