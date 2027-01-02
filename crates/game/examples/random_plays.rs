use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

use fastrand::Rng;
use sf_game::{Game, MapCategoryUI};
use sf_world::GameFiles;

const USAGE: &str = "usage: random_plays GAME_DATA FOLDER FIRST_SEED COUNT [--weapons]
       random_plays GAME_DATA FOLDER SEED --worlds";
const STEPS: usize = 1100;
const MAPS_EACH: usize = 6;
const WEAPONS: usize = 58;
const FRAMES_TO_THE_NEXT_MAP: usize = 230;

struct Play {
    random: Rng,
    acts: Vec<(usize, usize, String)>,
}

impl Play {
    fn new(random: Rng) -> Self {
        let mut play = Self { random, acts: vec![] };
        for player in 0..2 {
            play.hold(5 + 5 * player, player, "throw", 2);
        }
        play
    }

    fn written(mut self, steps: usize, maps: &[&String]) -> String {
        self.acts.sort_by_key(|(frame, ..)| *frame);
        let maps = maps.iter().map(|map| map.as_str()).collect::<Vec<_>>().join(" ");
        let mut text = format!("match\nsteps {steps}\nmaps {maps}\nplayer 0\nplayer 1\n");
        for (frame, player, act) in self.acts.iter().filter(|(frame, ..)| *frame < steps) {
            let _ = writeln!(text, "at {frame} {player} {act}");
        }
        text
    }

    fn act(&mut self, frame: usize, player: usize, act: impl Into<String>) {
        self.acts.push((frame, player, act.into()));
    }

    fn hold(&mut self, frame: usize, player: usize, key: &str, frames: usize) {
        self.act(frame, player, format!("press {key}"));
        self.act(frame + frames, player, format!("release {key}"));
    }

    fn act_at_random(&mut self, frame: usize, player: usize, with_weapons: bool) {
        let kinds = if with_weapons { 10 } else { 8 };
        match self.random.usize(..kinds) {
            0..=2 => {
                let [across, up] = [self.random.i32(-1..=1), self.random.i32(-1..=1)];
                self.act(frame, player, format!("move {across} {up}"));
            }
            3 => self.hold(frame, player, "jump", 4),
            4 => {
                let [across, up] = [self.random.i32(-10..=10), self.random.i32(-10..=10)];
                self.act(frame, player, format!("aim {} {}", f64::from(across) / 10.0, f64::from(up) / 10.0));
            }
            5 | 6 => {
                let frames = self.random.usize(3..20);
                self.hold(frame, player, "punch", frames);
            }
            7 => {
                let frames = self.random.usize(5..30);
                self.hold(frame, player, "block", frames);
            }
            8 => self.hold(frame, player, "throw", 2),
            _ => {
                let weapon = self.random.usize(1..=WEAPONS);
                self.act(frame, player, format!("take {weapon}"));
            }
        }
    }

    fn leave_the_start_room(&mut self) -> usize {
        self.act(100, 0, "hurt 500 1");
        100 + FRAMES_TO_THE_NEXT_MAP
    }

    fn fight(&mut self, from: usize, to: usize, with_weapons: bool) {
        for player in 0..2 {
            let mut frame = from + self.random.usize(..20);
            while frame < to {
                self.act_at_random(frame, player, with_weapons);
                frame += self.random.usize(4..40);
            }
        }
        let winner = self.random.usize(..2);
        self.act(to, winner, format!("hurt 500 {}", 1 - winner));
    }
}

fn play(seed: u64, maps: &[String], with_weapons: bool) -> String {
    let mut random = Rng::with_seed(seed);
    let chosen = random.choose_multiple(maps.iter(), MAPS_EACH);
    let mut play = Play::new(random);
    let mut from = 60;
    while from < STEPS {
        let to = from + play.random.usize(60..320);
        play.fight(from, to, with_weapons);
        from = to;
    }
    play.written(STEPS, &chosen)
}

fn play_on_every(maps: &[String], seed: u64) -> String {
    let mut play = Play::new(Rng::with_seed(seed));
    let mut from = play.leave_the_start_room();
    for _ in maps {
        let to = from + play.random.usize(150..260);
        play.fight(from, to, true);
        from = to + FRAMES_TO_THE_NEXT_MAP;
    }
    play.written(from - FRAMES_TO_THE_NEXT_MAP + 60, &maps.iter().collect::<Vec<_>>())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (options, words): (Vec<_>, Vec<_>) = words.into_iter().partition(|word| word.starts_with("--"));
    let is_given = |name: &str| options.iter().any(|option| option == name);
    let (data, folder, first, count) = match &words[..] {
        [data, folder, seed] if is_given("--worlds") => (data, folder, seed, None),
        [data, folder, first, count] if !is_given("--worlds") => (data, folder, first, Some(count.parse::<u64>()?)),
        _ => return Err(USAGE.into()),
    };
    let (folder, first): (_, u64) = (PathBuf::from(folder), first.parse()?);
    let game = Game::new(Arc::new(GameFiles::read(data.as_ref())?), 1)?;
    let categories = &game.map_selection_handler.categories;
    let maps_of = |category: &MapCategoryUI| -> Vec<String> {
        category.category_maps.iter().map(|map| map.map_index.clone()).collect()
    };
    std::fs::create_dir_all(&folder)?;
    if let Some(count) = count {
        let maps: Vec<String> = categories.iter().flat_map(maps_of).collect();
        for seed in first..first + count {
            let text = play(seed, &maps, is_given("--weapons"));
            std::fs::write(folder.join(format!("random-{seed}.play")), text)?;
        }
        return Ok(());
    }
    for category in categories {
        for (part, maps) in maps_of(category).chunks(MAPS_EACH).enumerate() {
            let name = format!("fights-{}-{}.play", category.category_name.to_lowercase(), part + 1);
            std::fs::write(folder.join(name), play_on_every(maps, first + part as u64))?;
        }
    }
    Ok(())
}
