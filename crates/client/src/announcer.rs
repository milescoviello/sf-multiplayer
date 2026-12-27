use std::error::Error;

use fastrand::Rng;
use sf_maps::draw::Art;

use crate::board::{Board, Sheet};

const COUNTED: [&str; 4] = ["3", "2", "1", "Fight"];
const SECONDS_PER_COUNT: f32 = 0.3;
const FRAMES_BEFORE_THE_COUNT: u8 = 3;
const SHOWN_ELSEWHERE: [&str; 4] = ["OnlineUI", "TextMeshPro - InputField", "CurrentMapInfo", "WinCounter"];

struct Count {
    waits_frames: u8,
    since: f32,
    said: usize,
}

pub struct Announcer {
    pub board: Board,
    winner: usize,
    counted: Vec<usize>,
    loading: usize,
    words: Vec<String>,
    count: Option<Count>,
    random: Rng,
}

impl Announcer {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("GameCanvas")?;
        let mut board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the game's canvas has no {name}"));
        let (winner, loading) = (find("Wintext")?, find("CodeState")?);
        let counted = COUNTED.into_iter().map(find).collect::<Result<_, _>>()?;
        let elsewhere: Vec<usize> = SHOWN_ELSEWHERE.into_iter().map(find).collect::<Result<_, _>>()?;
        for element in elsewhere {
            board.show(element, false);
        }
        let words = art.words_for_winners()?;
        Ok(Self { board, winner, counted, loading, words, count: None, random: Rng::new() })
    }

    pub fn praise(&mut self, color: [f32; 4]) {
        let words = self.random.choice(&self.words).map_or("", String::as_str);
        self.board.write(self.winner, words, color);
        self.board.show(self.winner, true);
    }

    pub fn stop_praising(&mut self) {
        self.board.show(self.winner, false);
    }

    pub fn count_down(&mut self) {
        self.count = Some(Count { waits_frames: FRAMES_BEFORE_THE_COUNT, since: 0.0, said: 0 });
    }

    pub fn tell_someone_loads(&mut self, is_loading: bool) {
        self.board.switch(self.loading, is_loading);
    }

    fn count(&mut self, seconds: f32) {
        let Some(count) = &mut self.count else { return };
        if count.waits_frames > 0 {
            count.waits_frames -= 1;
            return;
        }
        while count.since >= count.said as f32 * SECONDS_PER_COUNT {
            let Some(element) = self.counted.get(count.said) else {
                self.count = None;
                return;
            };
            self.board.show(*element, true);
            count.said += 1;
        }
        count.since += seconds;
    }

    pub fn step(&mut self, real_seconds: f32, seconds: f32) {
        self.count(real_seconds);
        self.board.step(real_seconds, seconds);
    }

    pub fn sheets(&self) -> Vec<Sheet> {
        self.board.sheets()
    }
}
