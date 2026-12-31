use std::path::Path;
use std::sync::Arc;

use sf_characters::Input;
use sf_game::{Controls, Game, WeaponsSpawn};
use sf_trainer::outcome::fighter_in;
use sf_trainer::starts::{DEVICES, Starts};
use sf_trainer::training::in_parallel;
use sf_trainer::view::{View, hip};
use sf_world::GameFiles;

const USAGE: &str = "find_tricks GAME_DATA [PATTERNS]";
const PLENTY: f32 = 100_000.0;
const MOST_BY_FIGHTING: f32 = 1000.0;
const HIGHEST_BY_JUMPING: f32 = 25.0;
const COST_OF_A_FALL: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pattern {
    period: usize,
    punches: [Option<usize>; 2],
    block: Option<(usize, usize)>,
    jump: Option<usize>,
    duck: Option<(usize, usize)>,
    turns_back: Option<(usize, usize)>,
    degrees: f32,
    degrees_in_a_block: f32,
    runs: bool,
}

const RUN: Pattern = Pattern {
    period: 20,
    punches: [None; 2],
    block: None,
    jump: None,
    duck: None,
    turns_back: None,
    degrees: 0.0,
    degrees_in_a_block: 0.0,
    runs: true,
};

fn within(span: Option<(usize, usize)>, frame: usize, period: usize) -> bool {
    span.is_some_and(|(from, length)| (frame + period - from) % period < length)
}

impl Pattern {
    fn draw(random: &mut fastrand::Rng, runs: bool) -> Self {
        let period = random.usize(4..=40);
        let degrees = |random: &mut fastrand::Rng| 15.0 * random.i32(-12..=12) as f32;
        let mut own = Self { period, runs, degrees: 0.0, ..RUN };
        for punch in &mut own.punches {
            *punch = random.bool().then(|| random.usize(..period));
        }
        own.block = random.bool().then(|| (random.usize(..period), random.usize(1..period)));
        own.jump = random.bool().then(|| random.usize(..period));
        own.duck = (random.u8(..4) == 0).then(|| (random.usize(..period), random.usize(1..=period)));
        own.turns_back = (random.u8(..6) == 0).then(|| (random.usize(..period), random.usize(1..=period / 3 + 1)));
        own.degrees = if random.bool() { degrees(random) } else { 0.0 };
        own.degrees_in_a_block = if random.bool() { degrees(random) } else { own.degrees };
        own
    }

    fn varied(mut self, random: &mut fastrand::Rng) -> Self {
        let other = Self::draw(random, self.runs);
        let near = |value: usize, random: &mut fastrand::Rng, period: usize| {
            (value as i64 + random.i64(-2..=2)).rem_euclid(period as i64) as usize
        };
        match random.u8(..9) {
            0 => self.period = (self.period as i64 + random.i64(-2..=2)).clamp(4, 40) as usize,
            1 => self.punches = other.punches,
            2 => self.block = other.block,
            3 => self.jump = other.jump,
            4 => self.duck = other.duck,
            5 => self.turns_back = other.turns_back,
            6 => self.degrees = (self.degrees + random.f32() * 20.0 - 10.0).clamp(-180.0, 180.0),
            7 => self.degrees_in_a_block = (self.degrees_in_a_block + random.f32() * 20.0 - 10.0).clamp(-180.0, 180.0),
            _ => {
                let period = self.period;
                self.block =
                    self.block.map(|(from, length)| (near(from, random, period), near(length, random, period).max(1)));
                self.jump = self.jump.map(|jump| near(jump, random, period));
                self.punches = self.punches.map(|punch| punch.map(|punch| near(punch, random, period)));
            }
        }
        let period = self.period;
        self.block = self.block.map(|(from, length)| (from % period, length.min(period - 1).max(1)));
        self.duck = self.duck.map(|(from, length)| (from % period, length.min(period)));
        self.turns_back = self.turns_back.map(|(from, length)| (from % period, length.min(period)));
        self.jump = self.jump.map(|jump| jump % period);
        self.punches = self.punches.map(|punch| punch.map(|punch| punch % period));
        self
    }

    fn input(&self, frame: usize, ahead: [f32; 2], way: f32) -> Input {
        let frame = frame % self.period;
        let blocks = within(self.block, frame, self.period);
        let degrees = if blocks { self.degrees_in_a_block } else { self.degrees } * -way;
        let (sine, cosine) = degrees.to_radians().sin_cos();
        let back = if within(self.turns_back, frame, self.period) { -1.0 } else { 1.0 };
        let punches = self.punches.contains(&Some(frame));
        Input {
            movement: [
                if self.runs { way * back } else { 0.0 },
                if within(self.duck, frame, self.period) { -1.0 } else { 0.0 },
            ],
            aim: [ahead[0] * cosine - ahead[1] * sine, ahead[0] * sine + ahead[1] * cosine],
            jump_pressed: self.jump == Some(frame),
            punch_pressed: punches,
            punch_held: punches,
            block_held: blocks,
            ..Input::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Speed,
    Height,
    Damage(Option<usize>),
    Guard(usize),
}

struct Scene {
    game: Game,
    way: f32,
}

fn step(game: &mut Game, inputs: [Input; 2]) {
    let controls = Controls { pressed: vec![], inputs: DEVICES.into_iter().zip(inputs).collect() };
    let seconds = game.files.pack.physics.step_seconds;
    game.frame(seconds, &controls);
}

fn toward_the_enemy(game: &Game, seat: usize) -> [f32; 2] {
    let from = fighter_in(game, seat).aim.at();
    let away = hip(game, 1 - seat).0 - from;
    let length = away.y.hypot(away.z).max(0.01);
    [-away.z / length, away.y / length]
}

fn score(scene: &Scene, pattern: &Pattern, goal: Goal, frames: usize) -> Option<f32> {
    let mut game = scene.game.clone();
    let from = hip(&game, 0).0;
    let before = [0, 1].map(|seat| fighter_in(&game, seat).health_handler.health);
    let mut highest = 0.0_f32;
    for frame in 0..frames {
        let (ahead, way) = match goal {
            Goal::Speed | Goal::Height => ([scene.way, 0.0], scene.way),
            _ => {
                let toward = toward_the_enemy(&game, 0);
                (toward, if toward[0] > 0.0 { 1.0 } else { -1.0 })
            }
        };
        let other = match goal {
            Goal::Guard(_) => Input {
                aim: toward_the_enemy(&game, 1),
                punch_pressed: frame % 2 == 0,
                punch_held: true,
                ..Input::default()
            },
            _ => Input::default(),
        };
        step(&mut game, [pattern.input(frame, ahead, way), other]);
        if fighter_in(&game, 0).info.is_dead {
            return None;
        }
        highest = highest.max(hip(&game, 0).0.y - from.y);
    }
    let lost = [0, 1].map(|seat| before[seat] - fighter_in(&game, seat).health_handler.health);
    if lost.into_iter().any(|lost| lost > MOST_BY_FIGHTING) || highest > HIGHEST_BY_JUMPING {
        return None;
    }
    Some(match goal {
        Goal::Speed => (from.z - hip(&game, 0).0.z) * scene.way,
        Goal::Height => highest,
        Goal::Damage(_) => lost[1] - lost[0],
        Goal::Guard(_) => -lost[0] + 1.0 * lost[1],
    })
}

struct Attempt {
    pattern: Pattern,
    score: f32,
    each: Vec<f32>,
}

fn judge(scenes: &[std::sync::Mutex<Scene>], attempts: &mut [Attempt], goal: Goal, frames: usize, threads: usize) {
    in_parallel(attempts, threads, |attempt| {
        let scores = scenes.iter().map(|scene| {
            let scene = {
                let scene = scene.lock().expect("a scene");
                Scene { game: scene.game.clone(), way: scene.way }
            };
            score(&scene, &attempt.pattern, goal, frames)
        });
        let scores: Vec<Option<f32>> = scores.collect();
        attempt.each = scores.iter().map(|score| score.unwrap_or(-COST_OF_A_FALL)).collect();
        let mut sorted = attempt.each.clone();
        sorted.sort_by(f32::total_cmp);
        let middle = sorted[sorted.len() / 2];
        attempt.score = middle + 0.2 * sorted[sorted.len() / 4] + 0.05 * sorted[0].max(-COST_OF_A_FALL);
    });
}

fn prepare(starts: &Starts, goal: Goal, random: &mut fastrand::Rng) -> Vec<Scene> {
    const WANTED: usize = 7;
    let mut scenes: Vec<(f32, Scene)> = Vec::new();
    for _ in 0..400 {
        let Ok(mut game) = starts.choose(2, random) else { continue };
        game.options.weapons_spawn = WeaponsSpawn::NEVER;
        game.manager.random_weapon_counter = 10_000.0;
        for _ in 0..45 {
            step(&mut game, [Input::default(); 2]);
        }
        let is_there =
            (0..2).all(|seat| fighter_in(&game, seat).info.is_grounded && !fighter_in(&game, seat).info.is_dead);
        if !is_there {
            continue;
        }
        for seat in 0..2 {
            let fighter = game.controller_handler.players[seat].fighter;
            game.brawl.fighters[fighter].health_handler.health = PLENTY;
        }
        match goal {
            Goal::Speed | Goal::Height => {
                for way in [-1.0, 1.0] {
                    let scene = Scene { game: game.clone(), way };
                    if let Some(run) = score(&scene, &RUN, Goal::Speed, 100) {
                        let rise = (hip(&game, 0).0.y - hip(&game, 1).0.y).abs();
                        scenes.push((run - rise, scene));
                    }
                }
            }
            Goal::Damage(weapon) => {
                for _ in 0..200 {
                    let toward = toward_the_enemy(&game, 0);
                    if (hip(&game, 0).0 - hip(&game, 1).0).magnitude() < 3.0 {
                        break;
                    }
                    step(&mut game, [RUN.input(0, toward, toward[0].signum()), Input::default()]);
                }
                let away = hip(&game, 0).0 - hip(&game, 1).0;
                if let Some(weapon) = weapon {
                    game.hand_over(game.controller_handler.players[0].fighter, weapon);
                }
                if away.magnitude() < 3.5 && !fighter_in(&game, 0).info.is_dead {
                    scenes.push((-away.y.abs(), Scene { game, way: 1.0 }));
                }
            }
            Goal::Guard(weapon) => {
                let away = hip(&game, 0).0 - hip(&game, 1).0;
                let is_clear = View::of(&mut game).is_clear[0][1];
                game.hand_over(game.controller_handler.players[1].fighter, weapon);
                if is_clear && (4.0..14.0).contains(&away.magnitude()) {
                    scenes.push((-away.y.abs(), Scene { game, way: 1.0 }));
                }
            }
        }
    }
    scenes.sort_by(|one, other| other.0.total_cmp(&one.0));
    let mut maps = Vec::new();
    scenes.retain(|(_, scene)| {
        let map = scene.game.manager.last_map_number.scene();
        let is_new = !maps.contains(&map);
        maps.push(map);
        is_new
    });
    scenes.into_iter().take(WANTED).map(|(_, scene)| scene).collect()
}

fn search(starts: &Starts, name: &str, goal: Goal, frames: usize, count: usize, random: &mut fastrand::Rng) {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let scenes: Vec<_> = prepare(starts, goal, random).into_iter().map(std::sync::Mutex::new).collect();
    if scenes.is_empty() {
        println!("{name}: no place to try it");
        return;
    }
    let runs = matches!(goal, Goal::Speed | Goal::Height | Goal::Damage(_));
    let plain = Pattern { runs, ..RUN };
    let known = [
        plain,
        Pattern { period: 19, jump: Some(0), ..plain },
        Pattern { period: 19, punches: [Some(0), None], ..plain },
        Pattern { period: 20, block: Some((0, 19)), ..plain },
    ];
    let new = |pattern| Attempt { pattern, score: 0.0, each: vec![] };
    let mut first: Vec<Attempt> = known.into_iter().map(new).collect();
    judge(&scenes, &mut first, goal, frames, threads);
    let by_hand: Vec<String> = first.iter().map(|attempt| format!("{:.1?}", attempt.each)).collect();
    let mut best: Vec<Attempt> = (0..count)
        .map(|_| {
            let runs = runs || random.bool();
            new(Pattern::draw(random, runs))
        })
        .collect();
    judge(&scenes, &mut best, goal, frames, threads);
    best.extend(first);
    for _ in 0..6 {
        best.sort_by(|one, other| other.score.total_cmp(&one.score));
        best.truncate(40);
        let mut next: Vec<Attempt> =
            (0..count / 6).map(|place| new(best[place % best.len()].pattern.varied(random))).collect();
        judge(&scenes, &mut next, goal, frames, threads);
        best.extend(next);
    }
    best.sort_by(|one, other| other.score.total_cmp(&one.score));
    println!(
        "== {name}: plain {}, jumping {}, punching {}, blocking {}",
        by_hand[0], by_hand[1], by_hand[2], by_hand[3]
    );
    for attempt in best.iter().take(3) {
        println!("   {:.1?}  {:?}", attempt.each, attempt.pattern);
    }
}

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let data = arguments.first().ok_or(USAGE)?;
    let count = arguments.get(1).map_or(Ok(3000), |count| count.parse().map_err(|_| USAGE))?;
    let files = Arc::new(GameFiles::read(Path::new(data))?);
    let mut random = fastrand::Rng::with_seed(7);
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let starts = Starts::new(&files, &[(2, 240)], threads, &mut random)?;
    let weapon = |name: &str| files.anatomy.armory.iter().position(|own| own.name.ends_with(name));
    search(&starts, "speed over 1.5 s", Goal::Speed, 90, count, &mut random);
    search(&starts, "height in 1.2 s", Goal::Height, 72, count, &mut random);
    search(&starts, "damage with bare hands in 2 s", Goal::Damage(None), 120, count, &mut random);
    for name in [" Sword", "spear", "LaserSword", "Blink Dagger", "Whip", "Shield"] {
        if let Some(weapon) = weapon(name) {
            search(&starts, &format!("damage with{name} in 2 s"), Goal::Damage(Some(weapon)), 120, count, &mut random);
        }
    }
    for name in ["AK 47", "Pistol", "Minigun"] {
        if let Some(weapon) = weapon(name) {
            let name = format!("guard against {name}, 2 s, own damage counts against it");
            search(&starts, &name, Goal::Guard(weapon), 120, count, &mut random);
        }
    }
    Ok(())
}
