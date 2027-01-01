use std::collections::BTreeMap;
use std::sync::Arc;

use sf_world::GameFiles;

use crate::actions::Choice;
use crate::arena::{Arena, Ending, no_aims};
use crate::habits::Habits;
use crate::head::{Fighter, Head};
use crate::outcome::died_by_itself;
use crate::settings::Settings;
use crate::starts::{Starts, map_of};
use crate::training::in_parallel;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub wins: [usize; 2],
    pub undecided: usize,
    pub habits: [Habits; 2],
    pub maps: BTreeMap<String, OnAMap>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OnAMap {
    pub fights: usize,
    pub won: usize,
    pub died_by_itself: usize,
}

impl Score {
    pub fn worst_maps(&self, count: usize) -> Vec<(&str, OnAMap)> {
        const ENOUGH_FIGHTS: usize = 10;
        let mut maps: Vec<_> = self.maps.iter().map(|(map, own)| (map.as_str(), *own)).collect();
        maps.retain(|(_, own)| own.fights >= ENOUGH_FIGHTS);
        maps.sort_by_key(|(_, own)| 1000 * own.won / own.fights);
        maps.truncate(count);
        maps
    }
}

struct Series {
    seed: u64,
    fights: usize,
    first_bot_sits_first: bool,
    score: Result<Score, String>,
}

fn settings_of(fighters: [&Fighter; 2]) -> Result<Settings, String> {
    let own = fighters.map(Fighter::settings);
    match own {
        [Some(one), Some(other)] if one.frames_per_decision != other.frames_per_decision => {
            Err("the two bots do not decide equally often".into())
        }
        [one, other] => Ok(one.or(other).unwrap_or_default()),
    }
}

pub fn compare(
    files: &Arc<GameFiles>,
    fighters: [&Fighter; 2],
    fights: usize,
    frames_a_second: Option<f32>,
) -> Result<Score, String> {
    const DIFFERENT_FIGHTS: usize = 120;
    let mut settings = settings_of(fighters)?;
    if let Some(rate) = frames_a_second {
        settings.matches = settings.matches.as_in_a_window(rate);
    }
    settings.check()?;
    let threads = settings.threads();
    let mut seeds = fastrand::Rng::with_seed(settings.seed);
    let starts = Starts::new(files, &[(2, DIFFERENT_FIGHTS.min(fights))], threads, &mut seeds)?;
    let count = (2 * threads).min(fights);
    let series = |index: usize| Series {
        seed: seeds.u64(..),
        fights: fights / count + usize::from(index < fights % count),
        first_bot_sits_first: index.is_multiple_of(2),
        score: Ok(Score::default()),
    };
    let mut all: Vec<Series> = (0..count).map(series).collect();
    in_parallel(&mut all, threads, |own| own.score = play(&starts, fighters, own, &settings));
    let mut sum = Score::default();
    for own in all {
        let Score { wins, undecided, habits, maps } = own.score?;
        for (sum, own) in sum.habits.iter_mut().zip(&habits) {
            sum.add(own);
        }
        sum.wins = [sum.wins[0] + wins[0], sum.wins[1] + wins[1]];
        sum.undecided += undecided;
        for (map, own) in maps {
            let sum = sum.maps.entry(map).or_default();
            sum.fights += own.fights;
            sum.won += own.won;
            sum.died_by_itself += own.died_by_itself;
        }
    }
    Ok(sum)
}

fn play(starts: &Starts, fighters: [&Fighter; 2], series: &Series, settings: &Settings) -> Result<Score, String> {
    let mut arena = Arena::new(starts, settings, 2, series.seed)?;
    let mut random = fastrand::Rng::with_seed(!series.seed);
    let mut heads = fighters.map(Head::of);
    let fighter_of = |seat: usize| if series.first_bot_sits_first { seat } else { 1 - seat };
    let mut score = Score::default();
    for habits in &mut score.habits {
        habits.fights = series.fights as u64;
    }
    for _ in 0..series.fights {
        for head in &mut heads {
            head.begin_a_fight(&mut random);
        }
        let ending = loop {
            let (mut choices, mut aims) = ([Choice::default(); 2], no_aims(2));
            for seat in 0..2 {
                if arena.is_alive(seat) {
                    (choices[seat], aims[seat]) = heads[fighter_of(seat)].choose(&arena, seat, &mut random);
                }
            }
            for seat in 0..2 {
                if arena.is_alive(seat) {
                    heads[fighter_of(seat)].foresee(&arena, seat, (&choices, &aims), &mut random);
                }
            }
            let turn = arena.step(&choices, &aims);
            for (seat, habits) in turn.habits.iter().enumerate() {
                score.habits[fighter_of(seat)].add(habits);
            }
            if let Some(ending) = turn.ending {
                break ending;
            }
        };
        let first = fighter_of(0);
        let on_this_map = score.maps.entry(map_of(&arena.game)).or_default();
        on_this_map.fights += 1;
        on_this_map.won += usize::from(ending == Ending::Won(first));
        on_this_map.died_by_itself += usize::from(died_by_itself(&arena.game, first));
        match ending {
            Ending::Won(seat) => score.wins[fighter_of(seat)] += 1,
            Ending::Undecided => score.undecided += 1,
        }
        arena.begin_again(starts)?;
    }
    Ok(score)
}
