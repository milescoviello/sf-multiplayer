use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::Scope;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sf_world::GameFiles;

use crate::arena::Arena;
use crate::bot::{About, Bot, Brain, Shapes};
use crate::file;
use crate::league::{League, OlderBot};
use crate::learner::{Learner, Lesson, Moments};
use crate::network::Network;
use crate::rollout::{Samples, Table, Tally};
use crate::settings::Settings;
use crate::starts::Starts;

const KIND: &str = "sf-training 6";
const SETTINGS: &str = "settings.toml";
const STATE: &str = "training.state";
const PROGRESS: &str = "progress.csv";
const BOTS: &str = "bots";
const NEWEST: &str = "newest.bot";
const BETWEEN_REPORTS: Duration = Duration::from_secs(10);
const BETWEEN_SAVES: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Totals {
    pub rounds: u64,
    pub decisions: u64,
    pub frames: u64,
    pub fights: u64,
    pub seconds: f64,
}

#[derive(Serialize, Deserialize)]
struct Header {
    shapes: Shapes,
    steps: [u64; 2],
    totals: Totals,
    rating: f32,
    older_bots: Vec<OlderBotOnDisk>,
}

#[derive(Serialize, Deserialize)]
struct OlderBotOnDisk {
    name: u64,
    rating: f32,
    lost_share: f32,
}

pub struct Training {
    folder: PathBuf,
    pub settings: Settings,
    pub totals: Totals,
    pub learner: Learner,
    pub league: League,
    starts: Starts,
    tables: Vec<Table>,
    random: fastrand::Rng,
}

#[derive(Default)]
struct Report {
    tally: Tally,
    lesson: Lesson,
    decisions: u64,
    frames: u64,
    rounds: u64,
}

fn path_of_a_bot(folder: &Path, name: u64) -> PathBuf {
    folder.join(BOTS).join(format!("{name:07}.bot"))
}

fn problem_with(path: &Path) -> impl Fn(std::io::Error) -> String {
    move |error| format!("{}: {error}", path.display())
}

impl Training {
    pub fn start(files: &Arc<GameFiles>, folder: &Path, settings: Option<Settings>) -> Result<Self, String> {
        let bots = folder.join(BOTS);
        fs::create_dir_all(&bots).map_err(problem_with(&bots))?;
        let path = folder.join(SETTINGS);
        let state = folder.join(STATE);
        let settings = match settings {
            None if path.exists() => {
                let text = fs::read_to_string(&path).map_err(problem_with(&path))?;
                Settings::read(&text).map_err(|error| format!("{}: {error}", path.display()))?
            }
            given => given.unwrap_or_default(),
        };
        settings.check()?;
        let text = toml::to_string(&settings).map_err(|error| error.to_string())?;
        fs::write(&path, text).map_err(problem_with(&path))?;
        let (totals, learner, league) =
            if state.exists() { load(folder, &settings)? } else { begin(folder, &settings)? };
        let mut random = fastrand::Rng::with_seed(settings.seed);
        (0..totals.rounds).for_each(|_| random = random.fork());
        let starts = Starts::new(files, &starts_for(&settings), settings.threads(), &mut random)?;
        let tables = (0..settings.count_of_matches()).map(|place| {
            let seed = random.u64(..);
            Ok(Table::new(Arena::new(&starts, &settings, settings.players_in(place), seed)?, !seed))
        });
        let tables = tables.collect::<Result<_, String>>()?;
        Ok(Self { folder: folder.to_path_buf(), settings, totals, learner, league, starts, tables, random })
    }

    pub fn round(&mut self) -> Result<(Tally, Lesson), String> {
        let threads = self.settings.threads();
        self.starts.renew(self.settings.matches.new_starts_per_round, threads, &mut self.random)?;
        let (brain, league, settings) = (&self.learner.brain, &self.league, &self.settings);
        let starts = &self.starts;
        let frames_before = self.frames();
        let mut slowest_first: Vec<&mut Table> = self.tables.iter_mut().collect();
        slowest_first.sort_by_key(|table| std::cmp::Reverse(table.took));
        in_parallel(&mut slowest_first, threads, |table| table.play(brain, league, starts, settings));
        let mut tally = Tally::default();
        for table in &mut self.tables {
            tally.add(std::mem::replace(&mut table.tally, Ok(Tally::default()))?);
        }
        for (bot, score) in &tally.against_older_bots {
            self.league.note(*bot, *score);
        }
        for (map, lost) in &tally.lost_on {
            self.starts.note(map, *lost);
        }
        let samples: Vec<&Samples> = self.tables.iter().map(|table| &table.samples).collect();
        let decisions = samples.iter().map(|own| own.len() as u64).sum::<u64>();
        let lesson = self.learner.learn(&samples, &self.settings.learning, threads, &mut self.random);
        self.totals.rounds += 1;
        self.learner.settle(self.totals.rounds, &self.settings.learning);
        self.totals.decisions += decisions;
        self.totals.fights += tally.fights;
        self.totals.frames += self.frames() - frames_before;
        if self.totals.rounds.is_multiple_of(self.settings.league.keep_a_bot_every) {
            let name = self.totals.rounds;
            self.save_a_bot(&path_of_a_bot(&self.folder, name))?;
            self.league.keep(name, self.learner.steady.mover.clone(), self.settings.league.most_bots);
        }
        Ok((tally, lesson))
    }

    fn frames(&self) -> u64 {
        self.tables.iter().map(|table| table.arena.frames).sum()
    }

    fn save_a_bot(&self, path: &Path) -> Result<(), String> {
        let Self { settings, totals, learner, league, .. } = self;
        let Totals { rounds: round, decisions, .. } = *totals;
        let about =
            About { shapes: learner.steady.shapes(), settings: *settings, round, decisions, rating: league.rating };
        Bot::save(path, &about, &learner.steady)
    }

    pub fn save(&self) -> Result<(), String> {
        let Learner { brain, steady, mover, judge } = &self.learner;
        let older = |bot: &OlderBot| OlderBotOnDisk { name: bot.name, rating: bot.rating, lost_share: bot.lost_share };
        let header = Header {
            shapes: brain.shapes(),
            steps: [mover.steps, judge.steps],
            totals: self.totals,
            rating: self.league.rating,
            older_bots: self.league.bots.iter().map(older).collect(),
        };
        let [weights, steady] = [brain, steady].map(Brain::weights);
        let moments = [[&mover.means[..], &judge.means], [&mover.squares, &judge.squares]];
        let floats = [weights, steady, moments[0], moments[1]].concat();
        file::save(&self.folder.join(STATE), KIND, &header, &floats)?;
        self.save_a_bot(&self.folder.join(NEWEST))
    }

    pub fn run(&mut self, stop: &AtomicBool) -> Result<(), String> {
        let (mut report, mut last_report, mut last_save) = (Report::default(), Instant::now(), Instant::now());
        while !stop.load(Ordering::Relaxed) {
            let (began, before) = (Instant::now(), self.totals);
            let (tally, lesson) = self.round()?;
            self.totals.seconds += began.elapsed().as_secs_f64();
            report.tally.add(tally);
            report.lesson = lesson;
            report.decisions += self.totals.decisions - before.decisions;
            report.frames += self.totals.frames - before.frames;
            report.rounds += 1;
            if last_report.elapsed() >= BETWEEN_REPORTS {
                self.report(&report, last_report.elapsed())?;
                (report, last_report) = (Report::default(), Instant::now());
            }
            if last_save.elapsed() >= BETWEEN_SAVES {
                self.save()?;
                last_save = Instant::now();
            }
        }
        self.save()
    }

    fn report(&self, report: &Report, time: Duration) -> Result<(), String> {
        const NAMES: &str = "round,hours,decisions,frames_per_second,decisions_per_second,fights,seconds_per_fight,\
                             undecided_share,score_against_older_bots,score_against_the_fixed_opponent,score_against_rivals,rating,away_from_usual_choices,value_error,change,\
                             time_with_a_weapon,share_of_shots_that_hit,degrees_off,punches,blocks,weapons,falls,broken_matches";
        let Report { tally, lesson, .. } = report;
        let share = |part: f64, all: usize| part / all.max(1) as f64;
        let older = &tally.against_older_bots;
        let score = share(older.iter().map(|(_, score)| f64::from(*score)).sum(), older.len());
        let fixed = &tally.against_the_fixed_opponent;
        let score_against_the_fixed = share(fixed.iter().map(|score| f64::from(*score)).sum(), fixed.len());
        let rivals = &tally.against_rivals;
        let score_against_rivals = share(rivals.iter().map(|score| f64::from(*score)).sum(), rivals.len());
        let fights = tally.fights as usize;
        let frames_per_fight =
            share(tally.decisions_in_fights as f64, fights) * self.settings.frames_per_decision as f64;
        let speed = |count: u64| count as f64 / time.as_secs_f64();
        let numbers = [
            self.totals.rounds as f64,
            self.totals.seconds / 3600.0,
            self.totals.decisions as f64,
            speed(report.frames),
            speed(report.decisions),
            self.totals.fights as f64,
            frames_per_fight / 60.0,
            share(tally.fights_nobody_won as f64, fights),
            score,
            score_against_the_fixed,
            score_against_rivals,
            f64::from(self.league.rating),
            lesson.habit,
            lesson.value,
            lesson.change,
        ];
        let habits = tally.habits.numbers();
        println!(
            "round {}: {:.1} million decisions, {:.0} frames/s, {:.1} s per fight, {:.0} % undecided, \
             {:.0} % against {} older bots, {:.0} % against the fixed one, {:.0} % against rivals, rating {:.0}, {:.2} away from the usual choices, \
             {:.0} % of the time with a weapon, {:.0} % of the shots hit, {} broken matches",
            self.totals.rounds,
            self.totals.decisions as f64 / 1e6,
            speed(report.frames),
            frames_per_fight / 60.0,
            100.0 * share(tally.fights_nobody_won as f64, fights),
            100.0 * score,
            self.league.bots.len(),
            100.0 * score_against_the_fixed,
            100.0 * score_against_rivals,
            self.league.rating,
            lesson.habit,
            100.0 * habits[0],
            100.0 * habits[1],
            tally.broken_matches,
        );
        let path = self.folder.join(PROGRESS);
        let is_new = !path.exists();
        let mut file = fs::OpenOptions::new().create(true).append(true).open(&path).map_err(problem_with(&path))?;
        let broken = [tally.broken_matches as f64];
        let numbers = numbers.iter().chain(&habits).chain(&broken).map(f64::to_string);
        let line = numbers.collect::<Vec<_>>().join(",");
        let lines = if is_new { format!("{NAMES}\n{line}\n") } else { format!("{line}\n") };
        file.write_all(lines.as_bytes()).map_err(problem_with(&path))
    }
}

fn starts_for(settings: &Settings) -> Vec<(usize, usize)> {
    let mut counts = [0; sf_game::MAX_PLAYERS + 1];
    (0..settings.count_of_matches()).for_each(|place| counts[settings.players_in(place)] += 1);
    let share = |count: usize| (settings.matches.starts * count).div_ceil(settings.count_of_matches());
    counts
        .into_iter()
        .enumerate()
        .filter(|(_, count)| *count > 0)
        .map(|(players, count)| (players, share(count)))
        .collect()
}

fn begin(folder: &Path, settings: &Settings) -> Result<(Totals, Learner, League), String> {
    let mut random = fastrand::Rng::with_seed(settings.seed);
    let shapes = Shapes::of(settings);
    let brain = Brain::new(shapes, &mut random);
    let mut league = League::default();
    let about = About { shapes, settings: *settings, round: 0, decisions: 0, rating: league.rating };
    Bot::save(&path_of_a_bot(folder, 0), &about, &brain)?;
    league.keep(0, brain.mover.clone(), settings.league.most_bots);
    Ok((Totals::default(), Learner::new(brain), league))
}

fn load(folder: &Path, settings: &Settings) -> Result<(Totals, Learner, League), String> {
    let path = folder.join(STATE);
    let (header, floats): (Header, Vec<f32>) = file::load(&path, KIND)?;
    let shapes = Shapes::of(settings);
    let count = shapes.count_of_weights();
    if header.shapes != shapes || floats.len() != 4 * count {
        return Err(format!(
            "{}: this training has networks of another size; take a new folder or the old `hidden` and `hidden_of_the_judge`",
            path.display()
        ));
    }
    let part = |index: usize| Brain::from_weights(shapes, floats[index * count..][..count].to_vec());
    let parts = (part(0), part(1), part(2), part(3));
    let (Some(brain), Some(steady), Some(means), Some(squares)) = parts else {
        return Err(format!("{}: it ends too early", path.display()));
    };
    let moments =
        |means: Network, squares: Network, steps| Moments { means: means.weights, squares: squares.weights, steps };
    let [steps_of_the_mover, steps_of_the_judge] = header.steps;
    let mover = moments(means.mover, squares.mover, steps_of_the_mover);
    let judge = moments(means.judge, squares.judge, steps_of_the_judge);
    let learner = Learner { brain, steady, mover, judge };
    let older = |bot: &OlderBotOnDisk| {
        let network = Arc::new(Bot::load(&path_of_a_bot(folder, bot.name))?.brain.mover);
        Ok(OlderBot { name: bot.name, rating: bot.rating, lost_share: bot.lost_share, network })
    };
    let bots = header.older_bots.iter().map(older).collect::<Result<_, String>>()?;
    Ok((header.totals, learner, League { bots, rating: header.rating }))
}

// A game can be handed to another thread but not looked at by two. Each copy makes the next ones, so 24 threads have theirs after
// five rounds: 36 copies one after the other took half of the time of a decision.
pub fn in_parallel_from<S: Clone + Send, T: Send>(
    first: S,
    things: &mut [T],
    threads: usize,
    work: impl Fn(&S, &mut T) + Sync,
) {
    let count = threads.min(things.len());
    let queue = Mutex::new(things.iter_mut());
    let run = |own: S| {
        loop {
            let Some(next) = queue.lock().expect("nothing fails while it is held").next() else { break };
            work(&own, next);
        }
    };
    std::thread::scope(|scope| hand_out(scope, first, count, &run));
}

fn hand_out<'scope, S: Clone + Send + 'scope>(
    scope: &'scope Scope<'scope, '_>,
    own: S,
    mut count: usize,
    run: &'scope (impl Fn(S) + Sync),
) {
    while count > 1 {
        let (half, copy) = (count / 2, own.clone());
        scope.spawn(move || hand_out(scope, copy, half, run));
        count -= half;
    }
    run(own);
}

pub fn in_parallel<T: Send>(things: &mut [T], threads: usize, work: impl Fn(&mut T) + Sync) {
    let queue = Mutex::new(things.iter_mut());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let Some(next) = queue.lock().expect("nothing fails while it is held").next() else { break };
                    work(next);
                }
            });
        }
    });
}
