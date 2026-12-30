mod dice;
mod game_manager;
mod level_selection;
mod map_selection_handler;
mod options_holder;
mod stat_level;
mod weapon_selection_handler;

use std::fmt::Write;

use dice::Dice;

const WANTED: &str = include_str!("answers.tsv");

pub struct Answers {
    text: String,
}

impl Answers {
    pub fn say(&mut self, words: impl std::fmt::Display) {
        writeln!(self.text, "{words}").expect("a string takes all");
    }

    pub fn ask(&mut self, function: &str, answer: Option<String>) {
        match answer {
            Some(answer) => self.say(format_args!("{function} {answer}")),
            None => self.say(format_args!("{function} fails")),
        }
    }
}

pub const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
pub const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

pub fn red_and_blue(panel_color: Option<[f32; 4]>) -> String {
    const AS_IT_WAS_DRAWN: [f32; 4] = [1.0; 4];
    let [red, _, blue, _] = panel_color.unwrap_or(AS_IT_WAS_DRAWN).map(f32::to_bits);
    format!("{red:08x} {blue:08x}")
}

pub fn yes(flag: bool) -> &'static str {
    if flag { "yes" } else { "no" }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold("x".into(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("a string takes all");
        text
    })
}

pub fn list(items: impl IntoIterator<Item = impl std::fmt::Display>) -> String {
    let items: Vec<String> = items.into_iter().map(|item| item.to_string()).collect();
    format!("[{}]", items.join(" "))
}

pub fn compare(script: &str, mut step: impl FnMut(&mut Dice, &mut Answers)) {
    let row = WANTED.lines().map(|row| row.split('\t').collect::<Vec<_>>()).find(|row| row[0] == script);
    let row = row.unwrap_or_else(|| panic!("no answers for {script}"));
    let steps: usize = row[1].parse().expect("a number of steps");
    let mut dice = Dice::begin(script);
    let mut answers = Answers { text: String::new() };
    for index in 0..steps {
        answers.say(format_args!("step {index}"));
        step(&mut dice, &mut answers);
    }
    if let Ok(folder) = std::env::var("SF_TEXTS") {
        std::fs::write(format!("{folder}/{script}.rust.txt"), &answers.text).expect("the folder is there");
    }
    assert_eq!(format!("{:016x}", dice::fingerprint(&answers.text)), row[2], "{script} answers something else");
}
