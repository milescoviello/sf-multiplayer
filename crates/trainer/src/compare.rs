use std::sync::Arc;

use sf_world::GameFiles;

use crate::actions::{Choice, draw};
use crate::arena::{Arena, Ending};
use crate::bot::Bot;
use crate::habits::Habits;
use crate::rollout::Mind;
use crate::settings::Settings;
use crate::sparring::Sparring;
use crate::training::in_parallel;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score {
    pub wins: [usize; 2],
    pub undecided: usize,
    pub habits: [Habits; 2],
}

#[derive(Clone, Debug)]
pub enum Fighter {
    Bot(Box<Bot>),
    Sparring,
}

enum Head<'a> {
    Bot(&'a Bot, Box<Mind>),
    Sparring(Sparring),
}

impl<'a> Head<'a> {
    fn of(fighter: &'a Fighter) -> Self {
        match fighter {
            Fighter::Bot(bot) => Self::Bot(bot, Box::new(Mind::of(&bot.network))),
            Fighter::Sparring => Self::Sparring(Sparring::default()),
        }
    }

    fn choose(
        &mut self,
        arena: &mut Arena,
        seat: usize,
        random: &mut fastrand::Rng,
    ) -> Result<(Choice, [f32; 2]), String> {
        match self {
            Self::Bot(bot, mind) => {
                let toward = arena.look(seat, &mut mind.features)?;
                Ok((draw(mind.think(&bot.network).0, random).0, toward))
            }
            Self::Sparring(sparring) => Ok(sparring.choose(arena.observe(seat)?, seat)),
        }
    }
}

struct Series {
    seed: u64,
    fights: usize,
    first_bot_sits_first: bool,
    score: Result<Score, String>,
}

fn settings_of(fighters: [&Fighter; 2]) -> Result<Settings, String> {
    let own = fighters.map(|fighter| match fighter {
        Fighter::Bot(bot) => Some(bot.about.settings),
        Fighter::Sparring => None,
    });
    let plays_like = |own: &Settings| (own.frames_per_decision, own.limits()[0]);
    match own {
        [Some(one), Some(other)] if plays_like(&one) != plays_like(&other) => {
            Err("the two bots decide, react or aim at a different speed".into())
        }
        [one, other] => Ok(one.or(other).unwrap_or_default()),
    }
}

pub fn compare(files: &Arc<GameFiles>, fighters: [&Fighter; 2], fights: usize) -> Result<Score, String> {
    let settings = Settings { players: 2, ..settings_of(fighters)? };
    let threads = settings.threads();
    let mut seeds = fastrand::Rng::with_seed(settings.seed);
    let count = (2 * threads).min(fights);
    let series = |index: usize| Series {
        seed: seeds.u64(..),
        fights: fights / count + usize::from(index < fights % count),
        first_bot_sits_first: index.is_multiple_of(2),
        score: Ok(Score::default()),
    };
    let mut all: Vec<Series> = (0..count).map(series).collect();
    in_parallel(&mut all, threads, |own| own.score = play(files, fighters, own, &settings));
    let mut sum = Score::default();
    for own in all {
        let Score { wins, undecided, habits } = own.score?;
        for (sum, own) in sum.habits.iter_mut().zip(&habits) {
            sum.add(own);
        }
        sum.wins = [sum.wins[0] + wins[0], sum.wins[1] + wins[1]];
        sum.undecided += undecided;
    }
    Ok(sum)
}

fn play(
    files: &Arc<GameFiles>,
    fighters: [&Fighter; 2],
    series: &Series,
    settings: &Settings,
) -> Result<Score, String> {
    let mut arena = Arena::new(Arc::clone(files), settings, series.seed)?;
    let mut random = fastrand::Rng::with_seed(!series.seed);
    let mut heads = fighters.map(Head::of);
    let fighter_of = |seat: usize| if series.first_bot_sits_first { seat } else { 1 - seat };
    let mut score = Score::default();
    for habits in &mut score.habits {
        habits.fights = series.fights as u64;
    }
    for _ in 0..series.fights {
        loop {
            let (mut choices, mut toward) = ([Choice::default(); 2], [[1.0, 0.0]; 2]);
            for seat in 0..2 {
                if arena.is_alive(seat) {
                    (choices[seat], toward[seat]) = heads[fighter_of(seat)].choose(&mut arena, seat, &mut random)?;
                }
            }
            let turn = arena.step(&choices, &toward)?;
            for (seat, habits) in turn.habits.iter().enumerate() {
                score.habits[fighter_of(seat)].add(habits);
            }
            match turn.ending {
                Some(Ending::Won(seat)) => score.wins[fighter_of(seat)] += 1,
                Some(Ending::Undecided) => score.undecided += 1,
                None => continue,
            }
            break;
        }
    }
    Ok(score)
}
