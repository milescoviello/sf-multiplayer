use std::error::Error;

use crate::board::Board;

const COUNTED: [&str; 4] = ["3", "2", "1", "Fight"];
const TIME_PER_MESSAGE: f32 = 0.3;
const FRAMES_BEFORE_THE_COUNT: u8 = 3;

#[derive(Clone, Copy)]
enum Waits {
    Frames(u8),
    Until(f64),
}

#[derive(Clone, Default)]
pub struct CountDown {
    counted: Vec<usize>,
    count: Option<(usize, Waits)>,
    realtime: f64,
}

impl CountDown {
    pub fn new(board: &Board) -> Result<Self, Box<dyn Error>> {
        let find = |name: &str| board.find(name).ok_or_else(|| format!("nothing to count down with: no {name}"));
        Ok(Self { counted: COUNTED.into_iter().map(find).collect::<Result<_, _>>()?, ..Self::default() })
    }

    pub fn count_down(&mut self) {
        self.count = Some((0, Waits::Frames(FRAMES_BEFORE_THE_COUNT)));
    }

    pub fn count(&mut self, board: &mut Board, realtime_seconds: f32) {
        self.realtime += f64::from(realtime_seconds);
        self.count = match self.count {
            Some((next, Waits::Frames(left @ 1..))) => Some((next, Waits::Frames(left - 1))),
            Some((next, Waits::Until(until))) if self.realtime < until => Some((next, Waits::Until(until))),
            Some((next, _)) => self.counted.get(next).map(|element| {
                board.show(*element, true);
                (next + 1, Waits::Until(self.realtime + f64::from(TIME_PER_MESSAGE)))
            }),
            None => None,
        };
    }
}
