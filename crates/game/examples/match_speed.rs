use std::path::Path;
use std::sync::Arc;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

use sf_characters::Input;
use sf_game::{Controls, Device, Game};
use sf_maps::UnityRandom;
use sf_world::GameFiles;

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const MEASURED_FOR: Duration = Duration::from_secs(8);
const FRAMES_BETWEEN_DECISIONS: usize = 6;
const DEVICES: [Device; 2] = [Device::Keyboard, Device::Gamepad(0)];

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

fn play(files: &Arc<GameFiles>, seed: i32) -> Result<[usize; 2], String> {
    let mut game = Game::new(files.clone(), seed)?;
    let mut random = UnityRandom::new(seed);
    let mut controls = Controls { pressed: DEVICES.to_vec(), inputs: vec![] };
    let started = Instant::now();
    let (mut frames, mut kills) = (0, 0);
    while started.elapsed() < MEASURED_FOR {
        if frames % FRAMES_BETWEEN_DECISIONS == 1 {
            controls.pressed.clear();
            controls.inputs = DEVICES.map(|device| (device, decide(&mut random))).to_vec();
        }
        game.frame(FRAME_SECONDS, &controls);
        for (_, input) in &mut controls.inputs {
            (input.jump_pressed, input.punch_pressed, input.throw_pressed) = (false, false, false);
        }
        frames += 1;
        kills = game.controller_handler.players.iter().map(|player| player.stats.deaths as usize).sum();
    }
    Ok([frames, kills])
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = std::env::args().nth(1).ok_or("usage: match_speed GAME_DATA")?;
    let files = Arc::new(GameFiles::read(Path::new(&data))?);
    for matches in [1, available_parallelism()?.get()] {
        let results: Vec<_> = std::thread::scope(|scope| {
            let running: Vec<_> = (1..=matches as i32)
                .map(|seed| {
                    scope.spawn({
                        let files = &files;
                        move || play(files, seed)
                    })
                })
                .collect();
            running.into_iter().map(std::thread::ScopedJoinHandle::join).collect()
        });
        let played: Vec<[usize; 2]> =
            results.iter().filter_map(|result| result.as_ref().ok()?.as_ref().ok()).copied().collect();
        let sum = |part: usize| played.iter().map(|played| played[part]).sum::<usize>();
        let per_second = sum(0) as f32 / MEASURED_FOR.as_secs_f32();
        println!(
            "{matches} matches at once: {per_second:.0} frames a second, {:.0} times real time, {} deaths, {} matches crashed",
            per_second * FRAME_SECONDS,
            sum(1),
            matches - played.len()
        );
    }
    Ok(())
}
