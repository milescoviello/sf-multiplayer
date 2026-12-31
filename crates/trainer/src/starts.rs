use std::panic::catch_unwind;
use std::sync::{Arc, Mutex};

use sf_characters::{Input, KILLING_BLOW};
use sf_game::{Controls, Device, Game, MAX_PLAYERS};
use sf_world::GameFiles;

use crate::outcome::fighter_in;
use crate::training::in_parallel;

pub const DEVICES: [Device; MAX_PLAYERS] =
    [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];
const FRAMES_UNTIL_SOMEONE_CAN_DIE: usize = 60;
const LONGEST_WAY_TO_A_FIGHT_IN_FRAMES: usize = 60 * 60;

// The way to the next map cost two fifths of all frames, so a fight begins as a copy of one that has just begun.
pub struct Starts {
    files: Arc<GameFiles>,
    of_each_count: Vec<Vec<Mutex<Game>>>,
    next: usize,
}

struct Order {
    players: usize,
    seed: i32,
    made: Result<Option<Game>, String>,
}

fn begin_a_fight(files: &Arc<GameFiles>, players: usize, seed: i32) -> Result<Game, String> {
    let mut game = Game::new(Arc::clone(files), seed)?;
    game.map_selection_handler.random_order_maps = true;
    let seconds = files.pack.physics.step_seconds;
    let inputs: Vec<_> = DEVICES[..players].iter().map(|device| (*device, Input::default())).collect();
    game.frame(seconds, &Controls { pressed: DEVICES[..players].to_vec(), inputs: inputs.clone() });
    let still = Controls { pressed: vec![], inputs };
    for _ in 0..FRAMES_UNTIL_SOMEONE_CAN_DIE {
        game.frame(seconds, &still);
    }
    for seat in 1..players {
        let fighter = game.controller_handler.players[seat].fighter;
        game.hurt(fighter, KILLING_BLOW, None);
    }
    for _ in 0..LONGEST_WAY_TO_A_FIGHT_IN_FRAMES {
        game.frame(seconds, &still);
        let is_everyone_there = (0..players).all(|seat| !fighter_in(&game, seat).info.is_dead);
        if game.manager.in_fight && game.manager.players_alive.len() == players && is_everyone_there {
            return Ok(game);
        }
    }
    Err("the first fight never began".into())
}

fn make(files: &Arc<GameFiles>, orders: &mut [Order], threads: usize) {
    in_parallel(orders, threads, |order| {
        let begin = || begin_a_fight(files, order.players, order.seed);
        order.made = catch_unwind(begin).unwrap_or_else(|_| Err("this fight broke".into())).map(Some);
    });
}

impl Starts {
    pub fn new(
        files: &Arc<GameFiles>,
        counts: &[(usize, usize)],
        threads: usize,
        random: &mut fastrand::Rng,
    ) -> Result<Self, String> {
        let each = counts.iter().flat_map(|(players, count)| std::iter::repeat_n(*players, *count));
        let mut orders: Vec<Order> =
            each.map(|players| Order { players, seed: random.i32(..), made: Ok(None) }).collect();
        make(files, &mut orders, threads);
        let mut own =
            Self { files: Arc::clone(files), of_each_count: (0..=MAX_PLAYERS).map(|_| vec![]).collect(), next: 0 };
        for order in orders {
            own.of_each_count[order.players].extend(order.made.ok().flatten().map(Mutex::new));
        }
        Ok(own)
    }

    pub fn renew(&mut self, count: usize, threads: usize, random: &mut fastrand::Rng) -> Result<(), String> {
        let places: Vec<(usize, usize)> = (0..=MAX_PLAYERS)
            .flat_map(|players| (0..self.of_each_count[players].len()).map(move |place| (players, place)))
            .collect();
        let chosen: Vec<(usize, usize)> =
            (0..count.min(places.len())).map(|step| places[(self.next + step) % places.len()]).collect();
        self.next = (self.next + count) % places.len().max(1);
        let mut orders: Vec<Order> = chosen
            .iter()
            .map(|(players, _)| Order { players: *players, seed: random.i32(..), made: Ok(None) })
            .collect();
        make(&self.files, &mut orders, threads);
        for ((players, place), order) in chosen.into_iter().zip(orders) {
            if let Ok(Some(game)) = order.made {
                self.of_each_count[players][place] = Mutex::new(game);
            }
        }
        Ok(())
    }

    pub fn choose(&self, players: usize, random: &mut fastrand::Rng) -> Result<Game, String> {
        let starts = self.of_each_count.get(players).filter(|starts| !starts.is_empty());
        let starts = starts.ok_or_else(|| format!("no fight for {players} players was prepared"))?;
        let mut game = starts[random.usize(..starts.len())].lock().map_err(|error| error.to_string())?.clone();
        game.stage.random = sf_maps::UnityRandom::new(random.i32(..));
        Ok(game)
    }
}
