use sf_game::Preferences;
use sf_incontrol::get_keybinding_string;

use crate::board::Board;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeybindingText {
    pub element: usize,
    pub keybinding: String,
}

impl KeybindingText {
    pub fn update_text(&self, board: &mut Board, preferences: &Preferences) {
        const ROOM_FOR_ALL_LETTERS: usize = 300;
        const LARGEST: usize = 45;
        let text = get_keybinding_string(&self.keybinding, preferences);
        if !text.is_empty() {
            board.write_text(self.element, &text);
            board.set_font_size(self.element, (ROOM_FOR_ALL_LETTERS / text.len()).min(LARGEST) as f32);
        }
    }
}
