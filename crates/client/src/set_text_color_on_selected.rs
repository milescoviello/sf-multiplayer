use crate::board::Board;

#[derive(Clone, Copy, Debug)]
pub struct SetTextColorOnSelected {
    pub text: usize,
    pub color: Option<[f32; 4]>,
}

impl SetTextColorOnSelected {
    pub fn start(board: &Board, text: usize) -> Self {
        Self { text, color: board.label(text).map(|label| label.color) }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Element, Screen};

    use super::SetTextColorOnSelected;
    use crate::answers::compare;
    use crate::board::Board;
    use crate::invented_screen::{element, label};

    #[test]
    fn a_button_remembers_the_color_of_its_text_as_in_the_game() {
        compare("SetTextColorOnSelected", |dice, answers| {
            dice.roll(1_000_000);
            let color = [0; 4].map(|_| dice.roll(5) as f32 / 4.0);
            let text = sf_maps::draw::Label { color, ..label() };
            let text = Element { label: Some(text), ..element(None, "text") };
            let board = Board::with(Screen { elements: vec![text], ..Screen::default() }, &[], HashMap::new());
            let own = SetTextColorOnSelected::start(&board, 0);
            let color = own.color.expect("a color").map(|part| format!("{:08x}", part.to_bits()));
            answers.say(color.join(" "));
        });
    }
}
