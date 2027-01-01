use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use sf_trainer::bot::Bot;
use sf_trainer::compare::{OnAMap, Score, compare};
use sf_trainer::foresight::Foresight;
use sf_trainer::head::Fighter;
use sf_trainer::settings::Settings;
use sf_trainer::training::Training;
use sf_world::GameFiles;
use signal_hook::consts::TERM_SIGNALS;
use signal_hook::flag;

const USAGE: &str = "sf-train GAME_DATA FOLDER [SETTINGS.toml]\nsf-train compare GAME_DATA ONE OTHER [FIGHTS [FRAMES_A_SECOND]]\n\
                     with FRAMES_A_SECOND the fights have the usual rules, as in a window\n\
                     ONE and OTHER are FILE.bot, sparring, instinct, rivals, gunner, decisive:SHARPNESS:FILE.bot or, thinking at once or from \
                     MILLISECONDS before the decision as in the window, think: or late:MILLISECONDS:[IDEAS,FORCED_IDEAS,PLANS,TRIES,DECISIONS_AHEAD,DECISIONS_HELD,FRAMES_A_SECOND:]FILE.bot";
const FIGHTS: usize = 1000;
const WORST_MAPS: usize = 8;
const SPARRING: &str = "sparring";
const INSTINCT: &str = "instinct";
const RIVALS: &str = "rivals";
const GUNNER: &str = "gunner";
const THINKING_AHEAD: &str = "think:";
const THINKING_LATE: &str = "late:";
const DECISIVE: &str = "decisive:";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        ["compare", data, one, other] => compare_bots(data, [one, other], FIGHTS, None),
        ["compare", data, one, other, fights, ref rate @ ..] if rate.len() < 2 => {
            match (fights.parse(), rate.first().map(|rate| rate.parse()).transpose()) {
                (Ok(fights), Ok(rate)) if fights > 0 => compare_bots(data, [one, other], fights, rate),
                _ => Err(USAGE.into()),
            }
        }
        [data, folder] if data != "compare" => train(data, folder, None),
        [data, folder, settings] if data != "compare" => train(data, folder, Some(settings)),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn read(data: &str) -> Result<Arc<GameFiles>, String> {
    GameFiles::read(Path::new(data)).map(Arc::new)
}

fn train(data: &str, folder: &str, settings: Option<&str>) -> Result<(), String> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in TERM_SIGNALS {
        let second_time = flag::register_conditional_shutdown(*signal, 1, Arc::clone(&stop));
        second_time.and_then(|_| flag::register(*signal, Arc::clone(&stop))).map_err(|error| error.to_string())?;
    }
    let settings = settings.map(|path| {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        Settings::read(&text).map_err(|error| format!("{path}: {error}"))
    });
    let mut training = Training::start(&read(data)?, Path::new(folder), settings.transpose()?)?;
    println!(
        "{} matches on {} threads, {} weights, {} rounds so far",
        training.settings.threads() * training.settings.matches_per_thread,
        training.settings.threads(),
        training.learner.brain.shapes().count_of_weights(),
        training.totals.rounds,
    );
    training.run(&stop)?;
    println!("saved after round {}", training.totals.rounds);
    Ok(())
}

fn fighter(name: &str) -> Result<Fighter, String> {
    if name == SPARRING {
        return Ok(Fighter::Sparring);
    }
    if name == INSTINCT {
        return Ok(Fighter::Instinct);
    }
    if name == RIVALS {
        return Ok(Fighter::Rivals);
    }
    if name == GUNNER {
        return Ok(Fighter::Gunner);
    }
    let load = |path: &str| Bot::load(Path::new(path)).map(Arc::new);
    if let Some((decisiveness, path)) = name.strip_prefix(DECISIVE).and_then(|rest| rest.split_once(':')) {
        let decisiveness = decisiveness.parse().map_err(|_| USAGE)?;
        return Ok(Fighter::Decisive(load(path)?, decisiveness));
    }
    let thinks = |rest: &str| {
        let (foresight, path) = match rest.split_once(':') {
            Some((numbers, path)) => (Foresight::read(numbers).ok_or(USAGE)?, path),
            None => (Foresight::default(), rest),
        };
        Ok::<_, String>((load(path)?, foresight))
    };
    if let Some((lead, rest)) = name.strip_prefix(THINKING_LATE).and_then(|rest| rest.split_once(':')) {
        let (bot, foresight) = thinks(rest)?;
        return Ok(Fighter::ThinkingLate(bot, foresight, lead.parse::<f32>().map_err(|_| USAGE)? / 1000.0));
    }
    match name.strip_prefix(THINKING_AHEAD) {
        Some(rest) => thinks(rest).map(|(bot, foresight)| Fighter::ThinkingAhead(bot, foresight)),
        None => Ok(Fighter::Bot(load(name)?)),
    }
}

fn compare_bots(data: &str, names: [&str; 2], fights: usize, frames_a_second: Option<f32>) -> Result<(), String> {
    let [one, other] = names.map(fighter);
    let score = compare(&read(data)?, [&one?, &other?], fights, frames_a_second)?;
    let Score { wins, undecided, habits, .. } = score;
    let share = |count: usize| 100.0 * count as f64 / fights as f64;
    for ((name, wins), habits) in names.iter().zip(wins).zip(habits) {
        println!("{name}: {wins} wins, {:.1} %\n{habits}", share(wins));
    }
    println!("undecided: {undecided}, {:.1} %", share(undecided));
    for (map, OnAMap { fights, won, died_by_itself }) in score.worst_maps(WORST_MAPS) {
        println!("{map}: {} won {won} of {fights} and died {died_by_itself} times without an enemy", names[0]);
    }
    Ok(())
}
