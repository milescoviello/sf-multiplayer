use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{direction, distance};

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct ReachForPlayer {
    pub force: f32,
    pub self_force: f32,
    pub damage: f32,
    pub range: f32,
    dmg_counter: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulls {
    pub pulls_itself: Vec3,
    pub pulls: Option<[Vec3; 2]>,
    pub damage: Option<f32>,
}

impl ReachForPlayer {
    pub fn fixed_update(&mut self, own: Vec3, target: Option<Vec3>, is_dead: bool, seconds: f32) -> Option<Pulls> {
        const HURTS_AFTER: f32 = 0.3;
        const DOWN: Vec3 = vec3(0.0, -1.0, 0.0);
        let target = target.filter(|_| !is_dead)?;
        let away = direction(own - target);
        let pulls_itself = -away * seconds * self.self_force * 0.5;
        if distance(own, target) >= self.range {
            self.dmg_counter = 0.0;
            return Some(Pulls { pulls_itself, pulls: None, damage: None });
        }
        self.dmg_counter += seconds;
        let hurts = self.dmg_counter > HURTS_AFTER && self.damage > 0.0;
        if hurts {
            self.dmg_counter = 0.0;
        }
        let pulls = [away, DOWN].map(|toward| toward * seconds * self.force * 0.5);
        Some(Pulls { pulls_itself, pulls: Some(pulls), damage: hurts.then_some(self.damage) })
    }
}

impl FromScript for ReachForPlayer {
    const SCRIPT: &'static str = "ReachForPlayer";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            force: values.number("force")?,
            self_force: values.number("selfForce")?,
            damage: values.number("damage")?,
            range: values.number("range")?,
            dmg_counter: 0.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Vec3, vec3};

    use super::ReachForPlayer;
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
    fn arms_reach_pull_and_hurt_as_in_the_game() {
        const STEP: f32 = 0.02;
        compare("ReachForPlayer", |dice, told| {
            dice.roll(1_000_000);
            let (force, self_force) = (dice.roll(900) as f32 / 7.0, dice.roll(900) as f32 / 7.0);
            let mut share = || dice.roll(17) as f32 / 8.0;
            let damage = share();
            let damage = dice.of(&[0.0, damage]);
            let range = dice.roll(17) as f32 / 8.0;
            let mut own = ReachForPlayer { force, self_force, damage, range, dmg_counter: 0.0 };
            let (mut hand, mut target, mut has_a_target) = (Vec3::ZERO, Vec3::ZERO, false);
            for _ in 0..40 {
                if dice.one_in(4) {
                    hand = spot(dice);
                }
                if dice.one_in(6) {
                    target = spot(dice);
                }
                has_a_target ^= dice.one_in(12);
                let is_dead = dice.one_in(12);
                if let Some(reach) = own.fixed_update(hand, has_a_target.then_some(target), is_dead, STEP) {
                    told.say(format_args!("pushes hand {} 5", words(reach.pulls_itself)));
                    for pull in reach.pulls.into_iter().flatten() {
                        told.say(format_args!("pushes torso {} 5", words(pull)));
                    }
                    if let Some(damage) = reach.damage {
                        told.say(format_args!("hurts player {}", bits(damage)));
                    }
                }
                told.say(bits(own.dmg_counter));
            }
        });
    }
}
