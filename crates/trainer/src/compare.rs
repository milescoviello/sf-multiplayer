use std::sync::Arc;

use sf_world::GameFiles;

use crate::actions::{Choice, draw};
use crate::arena::{Arena, Ending};
use crate::bot::Bot;
use crate::rollout::Mind;
use crate::settings::Settings;
use crate::training::in_parallel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    pub wins: [usize; 2],
    pub undecided: usize,
}

struct Series {
    seed: u64,
    fights: usize,
    first_bot_sits_first: bool,
    score: Result<Score, String>,
}

pub fn compare(files: &Arc<GameFiles>, bots: [&Bot; 2], fights: usize) -> Result<Score, String> {
    let [one, other] = bots.map(|bot| bot.about.settings);
    let plays_like = |own: &Settings| (own.frames_per_decision, own.limits()[0]);
    if plays_like(&one) != plays_like(&other) {
        return Err("the two bots decide, react or aim at a different speed".into());
    }
    let settings = Settings { players: 2, ..one };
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
    in_parallel(&mut all, threads, |own| own.score = play(files, bots, own, &settings));
    let mut sum = Score::default();
    for own in all {
        let Score { wins, undecided } = own.score?;
        sum.wins = [sum.wins[0] + wins[0], sum.wins[1] + wins[1]];
        sum.undecided += undecided;
    }
    Ok(sum)
}

fn play(files: &Arc<GameFiles>, bots: [&Bot; 2], series: &Series, settings: &Settings) -> Result<Score, String> {
    let mut arena = Arena::new(Arc::clone(files), settings, series.seed)?;
    let mut random = fastrand::Rng::with_seed(!series.seed);
    let mut minds = bots.map(|bot| Mind::of(&bot.network));
    let bot_of = |seat: usize| if series.first_bot_sits_first { seat } else { 1 - seat };
    let mut score = Score::default();
    for _ in 0..series.fights {
        loop {
            let (mut choices, mut toward) = ([Choice::default(); 2], [[1.0, 0.0]; 2]);
            for seat in (0..2).filter(|seat| arena.is_alive(*seat)).collect::<Vec<_>>() {
                let bot = bot_of(seat);
                toward[seat] = arena.look(seat, &mut minds[bot].features)?;
                choices[seat] = draw(minds[bot].think(&bots[bot].network).0, &mut random).0;
            }
            match arena.step(&choices, &toward)?.ending {
                Some(Ending::Won(seat)) => score.wins[bot_of(seat)] += 1,
                Some(Ending::Undecided) => score.undecided += 1,
                None => continue,
            }
            break;
        }
    }
    Ok(score)
}
