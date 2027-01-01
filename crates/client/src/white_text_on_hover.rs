use crate::board::Board;

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];

#[derive(Clone, Copy, Debug)]
pub struct WhiteTextOnHover {
    element: usize,
    text: usize,
}

impl WhiteTextOnHover {
    pub fn start(element: usize, text: usize) -> Self {
        Self { element, text }
    }

    pub fn update(self, board: &mut Board, selected: Option<usize>, hovered: &[usize]) {
        if selected == Some(self.element) || hovered.contains(&self.element) {
            self.begin_hover(board);
        } else {
            self.end_hover(board);
        }
    }

    pub fn begin_hover(self, board: &mut Board) {
        board.color_text(self.text, BLACK);
    }

    pub fn end_hover(self, board: &mut Board) {
        board.color_text(self.text, WHITE);
    }

    pub fn begin_select(self, board: &mut Board) {
        board.color_text(self.text, BLACK);
    }

    pub fn end_select(self, board: &mut Board) {
        board.color_text(self.text, WHITE);
    }

    pub fn on_pointer_enter(self, board: &mut Board) {
        self.begin_hover(board);
    }

    pub fn on_pointer_exit(self, board: &mut Board, currently_selected: Option<usize>) {
        if currently_selected != Some(self.element) {
            self.end_hover(board);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Element, Screen};

    use super::WhiteTextOnHover;
    use crate::answers::compare;
    use crate::board::Board;
    use crate::extended_input_module::{ExtendedInputModule, MOUSE_LEFT_ID};
    use crate::invented_screen::{element, label};

    #[test]
    fn texts_are_black_under_the_pointer_as_in_the_game() {
        compare("WhiteTextOnHover", |dice, answers| {
            dice.roll(1_000_000);
            let text = Element { label: Some(label()), ..element(None, "text") };
            let mut board = Board::with(Screen { elements: vec![text; 3], ..Screen::default() }, &[], HashMap::new());
            let own = [0, 1, 2].map(|button| WhiteTextOnHover::start(button, button));
            let mut module = ExtendedInputModule::default();
            for _ in 0..20 {
                let who = dice.roll(3) as usize;
                let currently_selected = (!dice.chance()).then(|| dice.roll(3) as usize);
                match dice.roll(9) {
                    0 => own[who].begin_hover(&mut board),
                    1 => own[who].end_hover(&mut board),
                    2 => own[who].begin_select(&mut board),
                    3 => own[who].end_select(&mut board),
                    4 => own[who].on_pointer_enter(&mut board),
                    5 => own[who].on_pointer_exit(&mut board, currently_selected),
                    _ => {
                        let selected = (!dice.chance()).then(|| dice.roll(3) as usize);
                        let hovered = (0..3).filter(|_| dice.one_in(3)).collect();
                        module.get_pointer_event_data(MOUSE_LEFT_ID).hovered = hovered;
                        let hovered = module.get_pointer_event_data(MOUSE_LEFT_ID).hovered.clone();
                        for script in own {
                            script.update(&mut board, selected, &hovered);
                        }
                    }
                }
                for text in 0..3 {
                    let color = board.label(text).expect("a text").color;
                    answers.say(color.map(|part| format!("{:08x}", part.to_bits())).join(" "));
                }
            }
        });
    }
}
