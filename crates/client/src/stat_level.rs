use std::error::Error;

use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::Board;

pub struct StatLevel {
    pub board: Board,
    text: usize,
}

impl StatLevel {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        const ROOT: usize = 0;
        let screen = art.screen_of_the_statistics()?;
        let mut board = Board::new(art, screen);
        board.show(ROOT, true);
        let text = board.find("Player Win").ok_or("the statistics have no place for their text")?;
        Ok(Self { board, text })
    }

    pub fn update(&mut self, frame: Frame, level: &sf_game::StatLevel) {
        self.board.write_text(self.text, &level.text);
        self.board.step(frame, false);
    }
}
