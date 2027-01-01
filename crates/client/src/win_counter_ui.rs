use std::error::Error;

use sf_maps::draw::Art;

use crate::board::Board;

const TEXTS: [&str; 4] =
    ["Player1WinCounterText", "Player2WinCounterText", "Player3WinCounterText", "Player4WinCounterText"];

#[derive(Clone, Copy, Debug, Default)]
pub struct WinCounterUI {
    player_win_texts: [usize; 4],
    is_enabled: bool,
}

impl WinCounterUI {
    pub fn new(board: &mut Board, art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let mut own = Self::default();
        for (text, name) in own.player_win_texts.iter_mut().zip(TEXTS) {
            *text = board.find(name).ok_or_else(|| format!("the game's canvas has no {name}"))?;
        }
        own.start(board, false, &art.player_colors()?);
        Ok(own)
    }

    fn start(&mut self, board: &mut Board, is_visible: bool, player_colors: &[[f32; 4]]) {
        self.toggle_win_counter_visibility(board, is_visible, &[]);
        for (text, color) in self.player_win_texts.iter().zip(player_colors) {
            board.color_text(*text, *color);
        }
    }

    pub fn refresh_win_texts(&self, board: &mut Board, wins: &[Option<u32>]) {
        if !self.is_enabled {
            return;
        }
        for (index, text) in self.player_win_texts.iter().enumerate() {
            let wins = wins.get(index).copied().flatten();
            board.show(*text, wins.is_some());
            if let Some(wins) = wins {
                board.write_text(*text, &wins.to_string());
            }
        }
    }

    pub fn toggle_win_counter_visibility(&mut self, board: &mut Board, is_visible: bool, wins: &[Option<u32>]) {
        self.is_enabled = is_visible;
        if is_visible {
            self.refresh_win_texts(board, wins);
        } else {
            for text in self.player_win_texts {
                board.show(text, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Element, Screen};

    use super::WinCounterUI;
    use crate::answers::{Answers, compare, yes};
    use crate::board::Board;
    use crate::invented_screen::{element, label};

    fn tell(answers: &mut Answers, board: &Board) {
        for text in 0..4 {
            let label = board.label(text).expect("a text");
            let color = label.color.map(|part| format!("{:08x}", part.to_bits())).join(" ");
            let shown = if label.text.is_empty() { "nothing" } else { &label.text };
            answers.say(format_args!("{} {shown} {color}", yes(board.is_on(text))));
        }
    }

    #[test]
    fn the_wins_stand_on_the_screen_as_in_the_game() {
        compare("WinCounterUI", |dice, answers| {
            dice.roll(1_000_000);
            let elements = ["1", "2", "3", "4"].map(|name| Element { label: Some(label()), ..element(None, name) });
            let mut board = Board::with(Screen { elements: elements.into(), ..Screen::default() }, &[], HashMap::new());
            let mut own = WinCounterUI { player_win_texts: [0, 1, 2, 3], is_enabled: false };
            let mut players = dice.some(0, 5, |dice, _| (!dice.one_in(4)).then(|| dice.roll(12)));
            let shows = dice.of(&[0, 1, 2]);
            own.toggle_win_counter_visibility(&mut board, shows == 1, &players);
            let colors: Vec<[f32; 4]> = (0..4).map(|_| [0; 4].map(|_| dice.roll(5) as f32 / 4.0)).collect();
            for (text, color) in own.player_win_texts.iter().zip(&colors) {
                board.color_text(*text, *color);
            }
            tell(answers, &board);
            for _ in 0..12 {
                match dice.roll(4) {
                    0 => own.toggle_win_counter_visibility(&mut board, dice.chance(), &players),
                    1 if !players.is_empty() => {
                        let who = dice.roll(players.len() as u32) as usize;
                        players[who] = players[who].map(|wins| wins + 1);
                    }
                    _ => own.refresh_win_texts(&mut board, &players),
                }
                tell(answers, &board);
            }
        });
    }
}
