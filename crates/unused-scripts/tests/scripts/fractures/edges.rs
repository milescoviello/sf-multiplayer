use sf_unused_scripts::ultimate_fracturing::die_timer::DieTimer;
use sf_unused_scripts::ultimate_fracturing::edges::{CapEdge, ClippedEdge, EdgeKey, SharedVertex};

use super::spot;
use crate::answers::{Answers, compare, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;

fn hash(dice: &mut Dice) -> i32 {
    dice.roll(4) as i32
}

fn cap_edge(dice: &mut Dice) -> CapEdge {
    let (hash1, hash2) = (hash(dice), hash(dice));
    let (v1, v2) = (spot(dice), spot(dice));
    CapEdge { v1, v2, hash1, hash2, length: share(dice, 4.0) }
}

fn number(shared: Option<SharedVertex>) -> i32 {
    match shared {
        None => 0,
        Some(SharedVertex::First) => 1,
        Some(SharedVertex::Second) => 2,
    }
}

fn compare_the_keys(dice: &mut Dice, told: &mut Answers) {
    let one = EdgeKey { a: hash(dice), b: hash(dice) };
    let mut other = EdgeKey { a: 0, b: 0 };
    let (a, b) = (hash(dice), hash(dice));
    other.set(a, b);
    told.say(format_args!("{} {} {}", yes(one == other), one.get_hash_code(), yes(one.compare_to(other.b, other.a))));
}

#[test]
fn edges_know_what_they_share() {
    compare("UltimateFracturing.Edges", |dice, told| {
        dice.roll(1_000_000);
        let (cap, other) = (cap_edge(dice), cap_edge(dice));
        let shared = [cap.shares_vertex1_of(&other), cap.shares_vertex2_of(&other)].map(number);
        told.say(format_args!("{} {} {} {} {}", shared[0], shared[1], word(cap.length), words(cap.v1), words(cap.v2)));
        let [old_index_a, old_index_b, new_index_a, new_index_b, clipped_index] = std::array::from_fn(|_| hash(dice));
        let clipped = ClippedEdge { old_index_a, old_index_b, new_index_a, new_index_b, clipped_index };
        let sought = hash(dice);
        let indices = [clipped.get_first_index(sought), clipped.get_second_index(sought)];
        told.say(format_args!("{} {} {}", indices[0], indices[1], clipped.clipped_index));
        compare_the_keys(dice, told);
        compare_the_keys(dice, told);
    });
}

#[test]
fn a_chunk_dies_when_its_time_is_over() {
    compare("UltimateFracturing.DieTimer", |dice, told| {
        dice.roll(1_000_000);
        let mut own = DieTimer::default();
        told.say(format_args!("{} {}", word(own.seconds_to_die), word(own.offscreen_life_time)));
        let drawn = share(dice, 16.0);
        own.seconds_to_die = dice.of(&[f32::INFINITY, drawn]);
        own.start();
        let mut is_dead = false;
        for _ in 0..12 {
            if is_dead {
                break;
            }
            is_dead = own.update(dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.25]));
            told.say(yes(!is_dead));
        }
    });
}
