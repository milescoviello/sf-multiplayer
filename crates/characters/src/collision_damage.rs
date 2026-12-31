use sf_physics::math::Vec3;
use sf_physics::script::direction;

#[derive(Clone, Copy, Debug)]
pub struct CollisionDamage {
    pub damage: f32,
    pub force: f32,
    pub self_force: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ram {
    pub push: Vec3,
    pub recoil: Vec3,
}

impl CollisionDamage {
    pub fn on_collision_enter(&self, own: Vec3, torso: Vec3) -> Ram {
        let toward = direction(torso - own);
        Ram { push: toward * self.force, recoil: toward * -self.self_force }
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Vec3, vec3};

    use super::CollisionDamage;
    use crate::answers::compare;
    use crate::dice::Dice;

    fn spot(dice: &mut Dice) -> Vec3 {
        let y = (dice.roll(33) as f32 - 16.0) / 8.0;
        vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 8.0)
    }

    fn bits(value: f32) -> String {
        format!("{:08x}", (value + 0.0).to_bits())
    }

    fn words(value: Vec3) -> String {
        value.to_array().map(bits).join(",")
    }

    #[test]
    fn a_rocket_hurts_and_pushes_whom_it_strikes_as_in_the_game() {
        const CRATE: u32 = 2;
        compare("CollisionDamage", |dice, told| {
            dice.roll(1_000_000);
            let is_online = dice.chance();
            dice.chance();
            let mut share = |parts: f32| dice.roll(17) as f32 / parts;
            let own = CollisionDamage { damage: share(0.3), force: share(0.7), self_force: share(0.7) };
            for _ in 0..6 {
                let (rocket, torso) = (spot(dice), spot(dice));
                if dice.roll(3) == CRATE {
                    continue;
                }
                let ram = own.on_collision_enter(rocket, torso);
                told.say(format_args!("hurts player {}", bits(own.damage)));
                let pushed = if is_online { "sends 4" } else { "pushes torso" };
                told.say(format_args!("{pushed} {} 2", words(ram.push)));
                told.say(format_args!("pushes rocket {} 2", words(ram.recoil)));
            }
        });
    }
}
