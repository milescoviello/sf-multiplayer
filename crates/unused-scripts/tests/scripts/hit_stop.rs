use sf_unused_scripts::hit_stop::HitStop;

use crate::answers::compare;

#[test]
fn time_stands_still_for_a_hit_as_in_the_game() {
    compare("PunchForce.HitStop", |dice, answers| {
        dice.roll(1_000_000);
        let (mut time_scale, mut now) = (dice.of(&[1.0, 0.5]), 0.0);
        let mut stop = Some(HitStop::begin(dice.roll(17) as f32 / 80.0, now, &mut time_scale));
        for _ in 0..20 {
            answers.say(format_args!("{:08x}", time_scale.to_bits()));
            now += dice.of(&[1.0 / 64.0, 1.0 / 60.0, 1.0 / 30.0]);
            stop = stop.and_then(|own| own.move_next(now, &mut time_scale));
        }
    });
}
