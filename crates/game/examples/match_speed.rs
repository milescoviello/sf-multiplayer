use std::hash::{DefaultHasher, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

use sf_characters::Input;
use sf_game::{Action, OBSERVATION_FLOATS, Reward, TrainingMatch};
use sf_maps::UnityRandom;
use sf_world::GameFiles;

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const MEASURED_FOR: Duration = Duration::from_secs(8);
const FRAMES_BETWEEN_DECISIONS: usize = 6;
const FIXED_MATCHES: usize = 16;
const TIMED_MATCHES: usize = 4;
const FIXED_FRAMES: usize = 20_000;
const RUNS: usize = 3;

fn decide(random: &mut UnityRandom) -> Input {
    let mut stick = || [random.between(-1.0, 1.0), random.between(-1.0, 1.0)];
    let (movement, aim) = (stick(), stick());
    let punches = random.value() < 0.4;
    Input {
        movement,
        aim,
        jump_pressed: random.value() < 0.15,
        punch_pressed: punches,
        punch_held: punches,
        throw_pressed: random.value() < 0.02,
        block_held: random.value() < 0.1,
        ..Input::default()
    }
}

struct Match {
    played: TrainingMatch,
    random: UnityRandom,
    inputs: Vec<Input>,
    frames: usize,
    observers: usize,
}

impl Match {
    fn new(files: &Arc<GameFiles>, number: usize, observers: usize) -> Result<Self, String> {
        let (seed, players) = (number as i32, if observers >= 3 || number.is_multiple_of(4) { 4 } else { 2 });
        let played = TrainingMatch::new(files.clone(), seed, players)?;
        let inputs = vec![Input::default(); players];
        Ok(Self { played, random: UnityRandom::new(seed), inputs, frames: 0, observers })
    }

    fn frame(&mut self) {
        for input in &mut self.inputs {
            if self.frames % FRAMES_BETWEEN_DECISIONS == 1 {
                *input = decide(&mut self.random);
            } else {
                (input.jump_pressed, input.punch_pressed, input.throw_pressed) = (false, false, false);
            }
        }
        self.played.frame(&self.inputs, FRAME_SECONDS).expect("training inputs match the players");
        for observer in 0..self.observers {
            let mut output = [0.0; OBSERVATION_FLOATS];
            self.played.write_observation(observer, &mut output).expect("observation buffer");
        }
        self.frames += 1;
    }

    fn note(&self, fingerprint: &mut impl Hasher) {
        self.played.note_physics(fingerprint);
    }
}

fn fingerprint(files: &Arc<GameFiles>, number: usize, observers: usize) -> Result<u64, String> {
    let mut played = Match::new(files, number, observers)?;
    let mut bits = DefaultHasher::new();
    for _ in 0..FIXED_FRAMES {
        played.frame();
        played.played.end_of_frame();
        played.note(&mut bits);
    }
    Ok(bits.finish())
}

fn microseconds_a_frame(files: &Arc<GameFiles>, number: usize, observers: usize) -> Result<f64, String> {
    let mut fastest = vec![Duration::MAX; FIXED_FRAMES];
    for _ in 0..RUNS {
        let mut played = Match::new(files, number, observers)?;
        for fastest in &mut fastest {
            let started = Instant::now();
            played.frame();
            *fastest = started.elapsed().min(*fastest);
        }
    }
    Ok(fastest.iter().sum::<Duration>().as_secs_f64() * 1e6 / FIXED_FRAMES as f64)
}

fn frames_in_a_while(files: &Arc<GameFiles>, number: usize, observers: usize) -> Result<usize, String> {
    let mut played = Match::new(files, number, observers)?;
    let started = Instant::now();
    while started.elapsed() < MEASURED_FOR {
        played.frame();
    }
    Ok(played.frames)
}

fn all_at_once<T: Send>(matches: usize, play: impl Fn(usize) -> Result<T, String> + Sync) -> Result<Vec<T>, String> {
    let play = &play;
    std::thread::scope(|scope| {
        let running: Vec<_> = (1..=matches).map(|number| scope.spawn(move || play(number))).collect();
        running.into_iter().map(|one| one.join().map_err(|_| "a match crashed")?).collect()
    })
}

fn parallel_benchmark(files: &Arc<GameFiles>, count: usize, observers: usize) -> Result<(), String> {
    let players = if observers >= 3 { 4 } else { 2 };
    let mut matches = Vec::with_capacity(count);
    for number in 1..=count {
        matches.push(TrainingMatch::new(files.clone(), number as i32, players)?);
    }
    let actions = vec![
        (0..players)
            .map(|player| Action {
                input: Input { movement: [if player % 2 == 0 { 1.0 } else { -1.0 }, 0.0], ..Input::default() },
            })
            .collect();
        count
    ];
    let observer_ids: Vec<usize> = (0..observers).collect();
    let mut observations = vec![0.0; count * observers * OBSERVATION_FLOATS];
    let mut rewards = vec![Reward::default(); count];
    let started = Instant::now();
    let mut completed = 0;
    while started.elapsed() < MEASURED_FOR {
        TrainingMatch::step_many(&mut matches, &actions, &observer_ids, &mut observations, &mut rewards)?;
        completed += count;
    }
    let per_second = completed as f32 / started.elapsed().as_secs_f32();
    println!("{count} matches with {observers} observers: {per_second:.0} matches a second");
    Ok(())
}

fn positive_usize(text: &str, name: &str) -> Result<usize, String> {
    let value = text.parse::<usize>().map_err(|_| format!("{name} must be a positive integer"))?;
    if value == 0 {
        return Err(format!("{name} must be a positive integer"));
    }
    Ok(value)
}

fn observer_count(text: &str) -> Result<usize, String> {
    let count = positive_usize(text, "observers")?;
    if count > 4 {
        return Err("observers must be between 1 and 4".into());
    }
    Ok(count)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (data, times, observers, parallel) = match &arguments[..] {
        [data] => (data, true, 0, None),
        [data, only] if only == "fingerprints" => (data, false, 0, None),
        [data, only, count] if only == "observations" => {
            let count = observer_count(count)?;
            (data, true, count, None)
        }
        [data, only, matches, observers] if only == "parallel" => {
            let count = positive_usize(matches, "matches")?;
            let observers = observer_count(observers)?;
            (data, false, observers, Some(count))
        }
        _ => {
            return Err(
                "usage: match_speed GAME_DATA [fingerprints|observations COUNT|parallel MATCHES OBSERVERS]".into()
            );
        }
    };
    let files = Arc::new(GameFiles::read(Path::new(data))?);
    if let Some(count) = parallel {
        return Ok(parallel_benchmark(&files, count, observers)?);
    }
    for (index, bits) in all_at_once(FIXED_MATCHES, |number| fingerprint(&files, number, observers))?.iter().enumerate()
    {
        println!("match {} {bits:016x}", index + 1);
    }
    if !times {
        return Ok(());
    }
    let mut sum = 0.0;
    for number in 1..=TIMED_MATCHES {
        let microseconds = microseconds_a_frame(&files, number, observers)?;
        println!("match {number}: {microseconds:.1} microseconds a frame");
        sum += microseconds / TIMED_MATCHES as f64;
    }
    println!("one core: {sum:.1} microseconds a frame, {:.0} times real time", 1e6 * f64::from(FRAME_SECONDS) / sum);
    let matches = available_parallelism()?.get();
    let frames: usize = all_at_once(matches, |number| frames_in_a_while(&files, number, observers))?.iter().sum();
    let per_second = frames as f32 / MEASURED_FOR.as_secs_f32();
    println!(
        "{matches} matches at once: {per_second:.0} frames a second, {:.0} times real time",
        per_second * FRAME_SECONDS
    );
    Ok(())
}
