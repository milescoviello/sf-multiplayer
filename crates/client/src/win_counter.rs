use std::error::Error;

use sf_maps::draw::Art;

use crate::board::Board;

const TEXTS: [&str; 4] =
    ["Player1WinCounterText", "Player2WinCounterText", "Player3WinCounterText", "Player4WinCounterText"];

#[derive(Default)]
pub struct WinCounter {
    root: usize,
    texts: [usize; 4],
    enabled: bool,
    wins: [Option<u32>; 4],
}

impl WinCounter {
    pub fn new(board: &mut Board) -> Result<Self, Box<dyn Error>> {
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the game's canvas has no {name}"));
        let root = find("WinCounter")?;
        let texts: [usize; 4] = TEXTS
            .map(find)
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| -> Box<dyn Error> { "the game's canvas has four WinCounter labels".into() })?;
        board.show(root, false);
        for text in texts {
            board.show(text, false);
        }
        Ok(Self { root, texts, enabled: false, wins: [None; 4] })
    }

    pub fn start(
        &mut self,
        board: &mut Board,
        art: &mut Art,
        visible: bool,
        wins: [Option<u32>; 4],
    ) -> Result<(), Box<dyn Error>> {
        for (text, color) in self.texts.iter().zip(art.player_colors()?) {
            board.write(*text, "0", color);
        }
        self.toggle(board, visible, wins);
        Ok(())
    }

    pub fn toggle(&mut self, board: &mut Board, visible: bool, wins: [Option<u32>; 4]) {
        self.enabled = visible;
        board.show(self.root, visible);
        if visible {
            self.refresh(board, wins);
        } else {
            for text in self.texts {
                board.show(text, false);
            }
        }
    }

    pub fn increment(&mut self, board: &mut Board, wins: [Option<u32>; 4]) {
        self.refresh(board, wins);
    }

    fn refresh(&mut self, board: &mut Board, wins: [Option<u32>; 4]) {
        if !self.enabled {
            return;
        }
        for (index, (text, wins)) in self.texts.into_iter().zip(wins).enumerate() {
            let changed = self.wins[index] != wins;
            self.wins[index] = wins;
            match wins {
                Some(wins) => {
                    board.show(text, true);
                    if changed {
                        board.write_text(text, &wins.to_string());
                    }
                }
                None => board.show(text, false),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Element, Filling, Frame, Picture, Screen};

    use super::WinCounter;
    use crate::board::Board;

    fn element(name: &str) -> Element {
        Element {
            name: name.into(),
            parent: None,
            is_active: true,
            frame: Some(Frame::default()),
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            label: None,
            picture: Some(Picture { sprite: None, color: [1.0; 4], filling: Filling::Solid, keeps_its_shape: false }),
            code_animation: None,
            state_animation: None,
            is_mask: false,
            stays_at_origin: false,
            selects_itself: false,
            button: None,
            colors_by_id: None,
        }
    }

    fn board() -> Board {
        let elements = std::iter::once(element("WinCounter"))
            .chain(
                ["Player1WinCounterText", "Player2WinCounterText", "Player3WinCounterText", "Player4WinCounterText"]
                    .map(element),
            )
            .collect();
        Board::with(Screen { elements }, &[], HashMap::new())
    }

    fn shown(board: &Board) -> Vec<usize> {
        board.sheets(None).iter().map(|sheet| sheet.element).collect()
    }

    #[test]
    fn visibility_and_refresh_follow_the_player_slots() {
        let mut board = board();
        let mut counter = WinCounter { root: 0, texts: [1, 2, 3, 4], enabled: false, wins: [None; 4] };
        counter.toggle(&mut board, true, [Some(2), None, Some(0), Some(5)]);
        assert!(counter.enabled);
        assert_eq!(counter.wins, [Some(2), None, Some(0), Some(5)]);
        let visible = shown(&board);
        assert!(visible.contains(&0) && visible.contains(&1) && visible.contains(&3) && visible.contains(&4));
        assert!(!visible.contains(&2));
        counter.increment(&mut board, [Some(3), None, Some(1), Some(5)]);
        assert_eq!(counter.wins, [Some(3), None, Some(1), Some(5)]);
        assert!(shown(&board).contains(&1) && !shown(&board).contains(&2));
        counter.toggle(&mut board, false, [None; 4]);
        assert!(!counter.enabled);
        assert_eq!(board.sheets(None).len(), 0);
    }
}
