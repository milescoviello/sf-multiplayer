use sf_maps::{Curve, Key};

use crate::dice::Dice;

pub fn curve(dice: &mut Dice) -> Curve {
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
