use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use internet::{GUEST, HOST, Internet};
use sf_characters::{CharacterStats, Input};
use sf_game::Happening;
use sf_maps::UnityRandom;
use sf_world::GameFiles;

#[path = "../tests/two_games/internet.rs"]
mod internet;

const SEATS: [usize; 2] = [HOST, GUEST];

fn plays_on(input: &mut Input, random: &mut UnityRandom) {
    let mut happens = |chance: f32| random.value() < chance;
    let (turns, aims) = (happens(0.05), happens(0.05));
    (input.jump_pressed, input.punch_pressed, input.punch_held) = (happens(0.03), happens(0.1), happens(0.5));
    (input.block_held, input.throw_pressed) = (happens(0.05), happens(0.004));
    if turns {
        input.movement[0] = random.range(-1, 2) as f32;
    }
    if aims {
        let (up, along) = random.between(0.0, std::f32::consts::TAU).sin_cos();
        input.aim = [along, up];
    }
}

fn what_both_count(stats: CharacterStats) -> [u32; 5] {
    [stats.wins, stats.kills, stats.deaths, stats.crown_steals, stats.weapons_picked_up]
}

struct Watch {
    farthest: [f32; 2],
    maps: usize,
    maps_with_other_counts: usize,
}

impl Watch {
    fn look(&mut self, internet: &Internet) {
        let is_alive = |on: usize, seat: usize| internet.fighter(on, seat).is_some_and(|own| !own.info.is_dead);
        if internet.games.iter().all(|game| game.manager.in_fight) {
            for seat in SEATS.into_iter().filter(|seat| SEATS.iter().all(|on| is_alive(*on, *seat))) {
                self.farthest[seat] = self.farthest[seat].max(internet.distance_between_both_views(seat));
            }
        }
        if internet.games[HOST].happened.contains(&Happening::MapComes) {
            self.tell_of_the_round(internet);
        }
    }

    fn tell_of_the_round(&mut self, internet: &Internet) {
        let counts = |on: usize| {
            SEATS.map(|seat| what_both_count(internet.fighter(on, seat).map(|own| own.stats).unwrap_or_default()))
        };
        let (host, guest) = (counts(HOST), counts(GUEST));
        let scene = internet.games[HOST].manager.last_map_number.scene();
        let [first, second] = std::mem::take(&mut self.farthest);
        println!(
            "{:7.1} s  map {:>3}  farthest apart {first:5.2} {second:5.2}  {}",
            internet.now,
            scene.map_or("own".into(), |scene| scene.to_string()),
            if host == guest { "both count the same".into() } else { format!("host {host:?} guest {guest:?}") }
        );
        self.maps += 1;
        self.maps_with_other_counts += usize::from(host != guest);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let usage = "usage: two_games GAME_DATA [PING_MS] [ROUNDS] [SEED]";
    let files = Arc::new(GameFiles::read(&PathBuf::from(arguments.next().ok_or(usage)?))?);
    let mut number = |default: i32| arguments.next().map_or(Ok(default), |own| own.parse::<i32>());
    let (ping_ms, rounds, seed) = (number(100)?, number(10)?, number(1)?);
    let mut internet = Internet::new(&files, seed, f64::from(ping_ms) / 1000.0);
    internet.meet();
    let mut random = UnityRandom::new(seed);
    let mut watch = Watch { farthest: [0.0; 2], maps: 0, maps_with_other_counts: 0 };
    while watch.maps < rounds as usize {
        internet.inputs.iter_mut().for_each(|input| plays_on(input, &mut random));
        internet.frame();
        watch.look(&internet);
    }
    let mut thrown = BTreeMap::new();
    for own in &internet.thrown {
        *thrown.entry(format!("{own:?}")).or_insert(0) += 1;
    }
    println!("{} maps, {} with other counts, thrown {thrown:?}", watch.maps, watch.maps_with_other_counts);
    Ok(())
}
