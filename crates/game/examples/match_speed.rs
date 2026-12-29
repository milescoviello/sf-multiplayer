use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

use sf_characters::Input;
use sf_game::{Controls, Device, Game};
use sf_maps::UnityRandom;
use sf_physics::math::Vec3;
use sf_world::GameFiles;

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const MEASURED_FOR: Duration = Duration::from_secs(8);
const FRAMES_BETWEEN_DECISIONS: usize = 6;
const DEVICES: [Device; 4] = [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];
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
    }
}

struct Match {
    game: Game,
    random: UnityRandom,
    controls: Controls,
    frames: usize,
}

impl Match {
    fn new(files: &Arc<GameFiles>, number: usize) -> Result<Self, String> {
        let (seed, players) = (number as i32, if number.is_multiple_of(4) { 4 } else { 2 });
        let controls = Controls { pressed: DEVICES[..players].to_vec(), inputs: vec![] };
        Ok(Self { game: Game::new(files.clone(), seed)?, random: UnityRandom::new(seed), controls, frames: 0 })
    }

    fn frame(&mut self) {
        if self.frames == 1 {
            self.controls.inputs = self.controls.pressed.drain(..).map(|device| (device, Input::default())).collect();
        }
        for (_, input) in &mut self.controls.inputs {
            if self.frames % FRAMES_BETWEEN_DECISIONS == 1 {
                *input = decide(&mut self.random);
            } else {
                (input.jump_pressed, input.punch_pressed, input.throw_pressed) = (false, false, false);
            }
        }
        self.game.frame(FRAME_SECONDS, &self.controls);
        self.frames += 1;
    }

    fn note(&self, fingerprint: &mut impl Hasher) {
        let scene = &self.game.stage.scene;
        for body in &scene.bodies {
            let (place, turn) = (body.center_to_world.position, body.center_to_world.rotation);
            let parts = [place, body.velocity, body.spin].into_iter().flat_map(Vec3::to_array);
            for part in parts.chain([turn.x, turn.y, turn.z, turn.w]) {
                part.to_bits().hash(fingerprint);
            }
        }
        for touch in scene.touches() {
            touch.shapes.hash(fingerprint);
        }
    }
}

fn fingerprint(files: &Arc<GameFiles>, number: usize) -> Result<u64, String> {
    let mut played = Match::new(files, number)?;
    let mut bits = DefaultHasher::new();
    for _ in 0..FIXED_FRAMES {
        played.frame();
        played.game.end_of_frame();
        played.note(&mut bits);
    }
    Ok(bits.finish())
}

fn microseconds_a_frame(files: &Arc<GameFiles>, number: usize) -> Result<f64, String> {
    let mut fastest = vec![Duration::MAX; FIXED_FRAMES];
    for _ in 0..RUNS {
        let mut played = Match::new(files, number)?;
        for fastest in &mut fastest {
            let started = Instant::now();
            played.frame();
            *fastest = started.elapsed().min(*fastest);
        }
    }
    Ok(fastest.iter().sum::<Duration>().as_secs_f64() * 1e6 / FIXED_FRAMES as f64)
}

fn frames_in_a_while(files: &Arc<GameFiles>, number: usize) -> Result<usize, String> {
    let mut played = Match::new(files, number)?;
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (data, times) = match &arguments[..] {
        [data] => (data, true),
        [data, only] if only == "fingerprints" => (data, false),
        _ => return Err("usage: match_speed GAME_DATA [fingerprints]".into()),
    };
    let files = Arc::new(GameFiles::read(Path::new(data))?);
    for (index, bits) in all_at_once(FIXED_MATCHES, |number| fingerprint(&files, number))?.iter().enumerate() {
        println!("match {} {bits:016x}", index + 1);
    }
    if !times {
        return Ok(());
    }
    let mut sum = 0.0;
    for number in 1..=TIMED_MATCHES {
        let microseconds = microseconds_a_frame(&files, number)?;
        println!("match {number}: {microseconds:.1} microseconds a frame");
        sum += microseconds / TIMED_MATCHES as f64;
    }
    println!("one core: {sum:.1} microseconds a frame, {:.0} times real time", 1e6 * f64::from(FRAME_SECONDS) / sum);
    let matches = available_parallelism()?.get();
    let frames: usize = all_at_once(matches, |number| frames_in_a_while(&files, number))?.iter().sum();
    let per_second = frames as f32 / MEASURED_FOR.as_secs_f32();
    println!(
        "{matches} matches at once: {per_second:.0} frames a second, {:.0} times real time",
        per_second * FRAME_SECONDS
    );
    Ok(())
}
