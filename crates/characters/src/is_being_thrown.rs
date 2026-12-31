use sf_physics::math::Vec3;
use sf_physics::script::direction;

#[derive(Clone, Copy, Debug)]
pub struct StruckByAThing {
    pub is_a_root: bool,
    pub layer: u8,
    pub player: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub damage: f32,
    pub push: Vec3,
    pub since_fallen: f32,
    pub shake: Vec3,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct IsBeingThrown {
    pub owner: Option<usize>,
    done: bool,
}

impl IsBeingThrown {
    pub fn by(owner: Option<usize>) -> Self {
        Self { owner, done: false }
    }

    pub fn on_collision_enter(&mut self, struck: StruckByAThing, velocity: Vec3) -> Option<Blow> {
        const LAYERS_PASSED: [u8; 2] = [26, 27];
        const DAMAGE: f32 = 36.0;
        const PUSHES_BY: f32 = 3000.0;
        const FALLS_FOR: f32 = 0.5;
        const SHAKES_BY: f32 = 0.4;
        let is_passed = struck.is_a_root || LAYERS_PASSED.contains(&struck.layer) || struck.player == self.owner;
        if is_passed || std::mem::replace(&mut self.done, true) {
            return None;
        }
        let toward = direction(velocity);
        Some(Blow { damage: DAMAGE, push: toward * PUSHES_BY, since_fallen: -FALLS_FOR, shake: toward * SHAKES_BY })
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Vec3, vec3};

    use super::{IsBeingThrown, StruckByAThing};
    use crate::answers::{compare, yes};
    use crate::dice::Dice;

    fn spot(dice: &mut Dice) -> Vec3 {
        let y = (dice.roll(33) as f32 - 16.0) / 8.0;
        vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
    }

    fn bits(value: f32) -> String {
        format!("{:08x}", (value + 0.0).to_bits())
    }

    fn words(value: Vec3) -> String {
        value.to_array().map(bits).join(",")
    }

    #[test]
    fn what_is_thrown_strikes_once_as_in_the_game() {
        const LIMBS: usize = 2;
        const LOOSE: usize = 3;
        compare("IsBeingThrown", |dice, told| {
            dice.roll(1_000_000);
            let mut own = IsBeingThrown::by(Some(0));
            let (mut since_fallen, mut is_gone) = ([2.0; LIMBS], false);
            for _ in 0..8 {
                let (position, velocity) = (spot(dice), spot(dice));
                let what = dice.roll(4) as usize;
                let player = (what < LIMBS).then_some(what);
                let struck = StruckByAThing { is_a_root: what == LOOSE, layer: dice.of(&[0, 0, 26, 27]), player };
                if let Some(blow) = own.on_collision_enter(struck, velocity) {
                    is_gone = true;
                    if let Some(limb) = player {
                        let (at, toward) = (words(position), words(velocity));
                        told.say(format_args!("hurts {} {at} {toward} one", bits(blow.damage)));
                        told.say(format_args!("pushes limb {} 1", words(blow.push)));
                        since_fallen[limb] = blow.since_fallen;
                    }
                    told.say(format_args!("shakes {}", words(blow.shake)));
                }
                told.say(format_args!("[{}]", since_fallen.map(bits).join(" ")));
            }
            told.say(yes(is_gone));
        });
    }
}
