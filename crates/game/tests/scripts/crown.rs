use sf_game::Crown;
use sf_physics::math::{Vec3, vec3};
use sf_stage::Coroutines;

use crate::level_selection::start;
use crate::{compare, list, yes};

#[test]
fn the_crown_goes_to_the_head_of_the_king_as_in_the_game() {
    compare("Crown", |dice, answers| {
        start(dice);
        let mut own = Crown::default();
        let mut coroutines = Coroutines::default();
        let mut heads = [Vec3::ZERO; 3];
        for _ in 0..40 {
            coroutines.begin_a_frame(1.0 / 64.0);
            let who = dice.roll(3) as usize;
            match dice.roll(8) {
                0 => {
                    dice.chance();
                    own.set_new_king(Some(who));
                }
                1 => {
                    dice.chance();
                    own.set_new_king(None);
                }
                2 => own.set_crown_level(dice.roll(5) as usize),
                3 => own.reset_king(),
                4 => heads[who] = vec3(0.0, dice.roll(40) as f32 / 3.0, dice.roll(40) as f32 / 7.0),
                6 => Crown::change_owner(&mut coroutines),
                _ => {}
            }
            own.update(|king| Some(heads[king]));
            coroutines.due_after_the_updates();
            let at = own.position.unwrap_or(Vec3::ZERO);
            let king = own.crown_barrer.map_or("-1".into(), |king| king.to_string());
            let levels = list(own.crown_levels.map(yes));
            let (y, z) = (at.y.to_bits(), at.z.to_bits());
            answers.say(format_args!("{king} {y:08x} {z:08x} {levels} {}", coroutines.how_many_wait()));
        }
    });
}
