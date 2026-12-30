use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

use fastrand::Rng;
use sf_game::Game;
use sf_world::GameFiles;

const USAGE: &str = "usage: random_plays GAME_DATA FOLDER FIRST_SEED COUNT [--weapons]";
const STEPS: usize = 1100;
const MAPS_EACH: usize = 6;
const WEAPONS: usize = 58;

struct Play {
    random: Rng,
    acts: Vec<(usize, usize, String)>,
}

impl Play {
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
    let mut play = Play { random: Rng::with_seed(seed), acts: vec![] };
    let chosen = play.random.choose_multiple(maps.iter(), MAPS_EACH);
    for player in 0..2 {
        play.hold(5 + 5 * player, player, "throw", 2);
    }
    let mut from = 60;
    while from < STEPS {
        let to = from + play.random.usize(60..320);
        play.fight(from, to, with_weapons);
        from = to;
    }
    play.acts.sort_by_key(|(frame, ..)| *frame);
    let maps = chosen.into_iter().map(String::as_str).collect::<Vec<_>>().join(" ");
    let mut text = format!("match\nsteps {STEPS}\nmaps {maps}\nplayer 0\nplayer 1\n");
    for (frame, player, act) in play.acts.iter().filter(|(frame, ..)| *frame < STEPS) {
        let _ = writeln!(text, "at {frame} {player} {act}");
    }
    text
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (options, words): (Vec<_>, Vec<_>) = words.into_iter().partition(|word| word.starts_with("--"));
    let [data, folder, first, count] = &words[..] else { return Err(USAGE.into()) };
    let (folder, first, count): (_, u64, u64) = (PathBuf::from(folder), first.parse()?, count.parse()?);
    let game = Game::new(Arc::new(GameFiles::read(data.as_ref())?), 1)?;
    let categories = &game.map_selection_handler.categories;
    let maps: Vec<String> =
        categories.iter().flat_map(|category| &category.category_maps).map(|map| map.map_index.clone()).collect();
    let with_weapons = options.iter().any(|option| option == "--weapons");
    std::fs::create_dir_all(&folder)?;
    for seed in first..first + count {
        std::fs::write(folder.join(format!("random-{seed}.play")), play(seed, &maps, with_weapons))?;
    }
    Ok(())
}
