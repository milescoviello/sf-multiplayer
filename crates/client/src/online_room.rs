use std::error::Error;

use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::Board;

pub struct OnlineRoom {
    pub board: Board,
    text: usize,
}

impl OnlineRoom {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("LocalCanvas")?;
        let board = Board::new(art, screen);
        let text = board.find("Nr").ok_or("the room does not count the players at its door")?;
        Ok(Self { board, text })
    }

    pub fn update(&mut self, frame: Frame, room: &sf_game::OnlineRoom) {
        self.board.write_text(self.text, &format!("{}/{}", room.players_close_enough, room.players_alive));
        self.board.step(frame, false);
    }
}
