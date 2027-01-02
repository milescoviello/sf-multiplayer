use sf_characters::Weapon;
use sf_game::Game;

use crate::outcome::fighter_in;

const USUAL: f32 = 0.79;

// Fights won of 500 that began with the weapon, against the same scripted fighter, where the same bot won 81.5 % without one.
// What is not here won 76 to 82 %.
const WON: [(usize, f32); 17] = [
    (35, 0.95),
    (60, 0.89),
    (4, 0.87),
    (1, 0.84),
    (61, 0.83),
    (6, 0.83),
    (34, 0.75),
    (15, 0.75),
    (62, 0.75),
    (63, 0.74),
    (24, 0.74),
    (3, 0.73),
    (41, 0.72),
    (37, 0.70),
    (22, 0.70),
    (28, 0.64),
    (21, 0.60),
];

fn worth_of(weapon: usize) -> f32 {
    WON.into_iter().find(|(known, _)| *known == weapon).map_or(USUAL, |(_, won)| won)
}

pub fn how_good(weapon: usize) -> f32 {
    const WORST: f32 = 0.2;
    const PER_FIGHT_WON: f32 = 6.0;
    (1.0 + PER_FIGHT_WON * (worth_of(weapon) - USUAL)).max(WORST)
}

pub fn is_worth_a_swap(held: usize, lies: usize) -> bool {
    const CLEARLY: f32 = 0.07;
    worth_of(lies) > worth_of(held) + CLEARLY
}

// A gun that is thrown in time does 55 damage no block stops. Only an M16 does more in the hand, where it wins 95 instead of 91 % of
// 1,000 fights, as long as its shots are not blocked: then 37 instead of 49 % of 3,000. From within 5, 10 or 13 instead of 8 the
// others win 84, 83 and 82 instead of 84 %.
pub fn is_thrown_within(weapon: usize, shots_come_back: bool) -> f32 {
    const USUALLY: f32 = 8.0;
    const M16: usize = 60;
    if weapon == M16 && !shots_come_back { 0.0 } else { USUALLY }
}

fn settings_of_the_held(game: &Game, seat: usize) -> Option<&Weapon> {
    let held = fighter_in(game, seat).held.as_ref()?;
    Some(&game.brawl.anatomy.armory[held.weapon].settings)
}

// One shot of a shotgun at the floor lifts its owner 12.3, a jump 2.8. Backward it carries 20 far in 1.5 seconds, a run 11.
pub fn kicks(game: &Game, seat: usize) -> bool {
    const AT_ONCE: f32 = 50.0;
    const PER_SECOND: f32 = 300.0;
    settings_of_the_held(game, seat).is_some_and(|own| {
        own.is_gun && (own.torso_recoil >= AT_ONCE || own.torso_recoil >= PER_SECOND * own.cooldown.max(0.01))
    })
}

// Each swing pushes the whole body: in 1.5 seconds a laser sword carries its owner 22 far or 11 high, a sword 19 far, a run alone
// 11. The blink dagger goes 31 far and misses the ground with it: 57 instead of 62 % of 2,400 fights won.
pub fn swings_carry(game: &Game, seat: usize) -> bool {
    const HARD_ENOUGH: f32 = 7.0;
    const KEEPS_FOR_THE_FIGHT: i64 = 5;
    let Some(held) = &fighter_in(game, seat).held else { return false };
    let own = &game.brawl.anatomy.armory[held.weapon].settings;
    !own.is_gun && own.swing_force_multiplier >= HARD_ENOUGH && held.bullets_left() > KEEPS_FOR_THE_FIGHT
}

#[cfg(test)]
mod tests {
    use super::{how_good, is_thrown_within, is_worth_a_swap};

    #[test]
    fn a_weapon_is_left_only_for_one_that_wins_clearly_more() {
        const M16: usize = 60;
        const PISTOL: usize = 0;
        const TIME_BUBBLE: usize = 21;
        assert!(is_worth_a_swap(PISTOL, M16) && is_worth_a_swap(TIME_BUBBLE, PISTOL));
        assert!(!is_worth_a_swap(M16, PISTOL) && !is_worth_a_swap(PISTOL, PISTOL));
        assert!(how_good(M16) > how_good(PISTOL) && how_good(TIME_BUBBLE) > 0.0);
        assert!(is_thrown_within(M16, false) < is_thrown_within(PISTOL, false));
        assert!(is_thrown_within(M16, true) >= is_thrown_within(PISTOL, false));
    }
}
