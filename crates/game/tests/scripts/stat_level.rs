use sf_characters::CharacterStats;
use sf_game::StatLevel;
use sf_maps::{StatPiece, StatWords, UnityRandom};

use crate::compare;
use crate::dice::Dice;
use crate::level_selection::start;

const CHECKS: [&str; 11] = [
    "CheckForBestKiller",
    "CheckForWorstKiller",
    "CheckForFallOut",
    "CheckForBulletHits",
    "CheckForPickups",
    "CheckForBulletFired",
    "CheckForPunches",
    "CheckForBlocks",
    "CheckForBulletMissed",
    "CheckForCrownSteals",
    "CheckForThrows",
];
const COLORS: [&str; 4] = ["YELLOW", "BLUE", "RED", "GREEN"];

fn words() -> StatWords {
    let piece = |word: &str| match word {
        "player" => StatPiece::Player,
        "number" => StatPiece::Number,
        text => StatPiece::Text(".".repeat(text[1..].parse().expect("a length"))),
    };
    let wordings = include_str!("wordings.tsv").lines().map(|row| {
        let mut cells = row.split('\t');
        let check = cells.next().expect("a check").to_owned();
        (check, cells.map(|wording| wording.split(' ').map(piece).collect()).collect())
    });
    StatWords { colors: COLORS.map(str::to_owned).to_vec(), wordings: wordings.collect() }
}

fn stats(mut count: impl FnMut() -> u32) -> CharacterStats {
    CharacterStats {
        wins: count(),
        kills: count(),
        deaths: count(),
        suicides: count(),
        falls: count(),
        crown_steals: count(),
        bullets_hit: count(),
        bullets_missed: count(),
        bullets_shot: count(),
        blocks: count(),
        punches_landed: count(),
        weapons_picked_up: count(),
        weapons_thrown: count(),
    }
}

fn level(dice: &mut Dice) -> (UnityRandom, Vec<(usize, CharacterStats)>) {
    let random = start(dice);
    let mut players = Vec::new();
    for _ in 0..dice.roll(5) {
        let player_id = dice.roll(5) as usize;
        let is_ai = dice.one_in(5);
        let own = stats(|| dice.roll(5));
        if !is_ai {
            players.push((player_id, own));
        }
    }
    players.reverse();
    (random, players)
}

fn shape(text: &str) -> String {
    let is_a_name = |letters: &str| COLORS.contains(&letters);
    let mut words = text.split_inclusive(|letter: char| !letter.is_ascii_alphabetic());
    let mut shape = String::new();
    for word in &mut words {
        let letters = word.trim_end_matches(|letter: char| !letter.is_ascii_alphabetic());
        shape += &if is_a_name(letters) { letters.to_owned() } else { ".".repeat(letters.len()) };
        shape += &word[letters.len()..];
    }
    shape
}

#[test]
fn the_statistics_name_who_the_game_names() {
    let words = words();
    compare("StatLevel.Checks", |dice, answers| {
        let (mut random, players) = level(dice);
        answers.ask("StartStatLevel", Some("nothing".into()));
        for (check, name) in CHECKS.iter().enumerate() {
            let text = StatLevel::check_for(check, &words, &players, &mut random);
            answers.say(format_args!("{name} {}", shape(&text)));
        }
    });
}

#[test]
fn the_statistics_type_themselves_as_in_the_game() {
    let words = words();
    compare("StatLevel", |dice, answers| {
        let (mut random, players) = level(dice);
        let mut own = StatLevel::start_stat_level(0.0);
        answers.ask("Start", Some("nothing".into()));
        let mut now = 0.0;
        for _ in 0..2600 {
            let seconds = dice.of(&[1.0, 2.0, 3.0]) / 64.0;
            now += f64::from(seconds);
            own.play_stats((seconds, now), &words, &players, &mut random);
            answers.ask("Update", Some("nothing".into()));
            answers.say(shape(&own.text));
        }
    });
}

#[test]
fn random_statistics_are_those_of_the_game() {
    compare("CharacterStats.SetRandomStats", |dice, answers| {
        let mut random = start(dice);
        let mut own = stats(|| dice.roll(100));
        own.set_random_stats(|from, to| random.range(from, to));
        answers.ask("SetRandomStats", Some("nothing".into()));
        answers.ask("GetString", Some(own.get_string()));
    });
}
