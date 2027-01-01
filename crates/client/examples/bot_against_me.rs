use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sf_characters::KILLING_BLOW;
use sf_client::bots::Bots;
use sf_game::{Controls, Device, Game, Happening};
use sf_trainer::head::Fighter;
use sf_trainer::pilots::Pilots;
use sf_trainer::thinker::Punctuality;
use sf_world::GameFiles;

const USAGE: &str = "bot_against_me GAME_DATA FOLDER me|me-think SECONDS FRAMES_A_SECOND SEED";
const BOT: Device = Device::Gamepad(usize::MAX - 1);
const ME: Device = Device::Keyboard;

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [data, folder, mode, seconds, rate, seed] = &arguments[..] else { return Err(USAGE.into()) };
    let number = |text: &String| text.parse::<f32>().map_err(|error| format!("{error}: {text}\n{USAGE}"));
    let (seconds, step) = (number(seconds)?, 1.0 / number(rate)?);
    let mut game = Game::new(Arc::new(GameFiles::read(Path::new(data))?), number(seed)? as i32)?;
    game.map_selection_handler.random_order_maps = true;
    let mut bots = Bots::open(Path::new(folder), Some(mode))?;
    let mut me = Pilots::new(&[Fighter::Sparring], 5);
    let (mut wins_of_the_bot, mut wins_of_me, mut passed) = (0, 0, 0.0);
    let (began, mut pressed) = (Instant::now(), vec![BOT, ME]);
    while passed < seconds {
        const SECONDS_IN_THE_ROOM: f32 = 5.0;
        let mut inputs = vec![];
        if let Some(seat) = game.controller_handler.players.iter().position(|player| player.device == ME) {
            inputs.push((BOT, bots.inputs(&mut game, step)[0]));
            inputs.push((ME, me.input_in(seat, &mut game, step)));
        }
        game.frame(step, &Controls { pressed: std::mem::take(&mut pressed), inputs });
        let happened = game.happened.clone();
        for happening in &happened {
            if let Happening::Won { winner: Some(winner), .. } = happening {
                let of_me =
                    game.controller_handler.players.iter().any(|own| own.fighter == *winner && own.device == ME);
                if of_me { wins_of_me += 1 } else { wins_of_the_bot += 1 }
            }
        }
        bots.hear(&mut game, &happened);
        let is_time_to_leave = passed < SECONDS_IN_THE_ROOM && passed + step >= SECONDS_IN_THE_ROOM;
        if is_time_to_leave && game.manager.still_in_menu {
            let fighter = game.controller_handler.players[0].fighter;
            game.hurt(fighter, KILLING_BLOW, None);
        }
        passed += step;
        std::thread::sleep(Duration::from_secs_f32(passed).saturating_sub(began.elapsed()));
    }
    println!("{mode} at {rate} frames a second: the bot won {wins_of_the_bot}, the fighter in my seat {wins_of_me}");
    let Punctuality { in_time, late } = bots.punctuality();
    println!("{in_time} of {} answers came in time", in_time + late);
    Ok(())
}
