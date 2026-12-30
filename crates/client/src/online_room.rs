use std::error::Error;

use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::Board;

struct Counter {
    board: Board,
    text: usize,
}

impl Counter {
    fn new(art: &mut Art, canvas: &str, text: &str) -> Result<Self, Box<dyn Error>> {
        let mut board = board_of(art, canvas)?;
        board.show(0, true);
        let text = board.find(text).ok_or_else(|| format!("{canvas} does not count the players at the door"))?;
        Ok(Self { board, text })
    }
}

fn board_of(art: &mut Art, branch: &str) -> Result<Board, Box<dyn Error>> {
    let screen = art.screen(branch)?;
    Ok(Board::new(art, screen))
}

pub struct OnlineRoom {
    counters: [Counter; 2],
    signs_on_the_boxes: Board,
}

impl OnlineRoom {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let mut signs_on_the_boxes = board_of(art, "Map")?;
        let online_side = signs_on_the_boxes.find("Right").ok_or("the room has no online side")?;
        signs_on_the_boxes.show(online_side, true);
        let counters = [Counter::new(art, "LocalCanvas", "Nr")?, Counter::new(art, "OnlineCanvas", "LocalNR")?];
        Ok(Self { counters, signs_on_the_boxes })
    }

    pub fn boards(&self) -> impl Iterator<Item = &Board> {
        self.counters.iter().map(|counter| &counter.board).chain([&self.signs_on_the_boxes])
    }

    pub fn update(&mut self, frame: Frame, room: &sf_game::OnlineRoom) {
        for Counter { board, text } in &mut self.counters {
            board.write_text(*text, &format!("{}/{}", room.players_close_enough, room.players_alive));
            board.step(frame, false);
        }
        self.signs_on_the_boxes.step(frame, false);
    }

    pub fn end_of_frame(&mut self) {
        self.counters.iter_mut().for_each(|counter| counter.board.end_of_frame());
        self.signs_on_the_boxes.end_of_frame();
    }
}
