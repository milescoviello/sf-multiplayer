use sf_game::Preferences;
use sf_maps::draw::OptionButton;

use crate::board::Board;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionsButton {
    pub button: usize,
    pub values: Vec<String>,
    pub locked: bool,
    pub(crate) is_started: bool,
    current_index: usize,
    text: usize,
    preference: String,
}

impl OptionsButton {
    pub fn new(own: &OptionButton) -> Self {
        Self {
            button: own.button,
            values: own.values.clone(),
            locked: false,
            is_started: false,
            current_index: 0,
            text: own.text,
            preference: own.row.clone(),
        }
    }

    pub(crate) fn is_for(&self, preference: &str) -> bool {
        self.preference == preference
    }

    pub(crate) fn start(&mut self, board: &mut Board, preferences: &Preferences) {
        self.is_started = true;
        let saved = preferences.get(&self.preference).map_or(0, |index| usize::try_from(*index).unwrap_or(0));
        self.current_index = saved.min(self.values.len().saturating_sub(1));
        self.write_the_value(board);
    }

    fn write_the_value(&self, board: &mut Board) {
        if let Some(value) = self.values.get(self.current_index) {
            board.write_text(self.text, value);
        }
    }

    pub fn init(&mut self, board: &mut Board, is_allowed_to_change_options: bool) {
        if is_allowed_to_change_options { self.unlock_button(board) } else { self.lock_button(board) }
    }

    fn lock_button(&mut self, board: &mut Board) {
        if let Some(image) = self.lock(board) {
            board.show(self.text, false);
            board.show(image, true);
            self.locked = true;
        }
    }

    fn unlock_button(&mut self, board: &mut Board) {
        if let Some(image) = self.lock(board) {
            board.show(image, false);
        }
        board.show(self.text, true);
        self.locked = false;
    }

    fn lock(&self, board: &Board) -> Option<usize> {
        board.find_object(self.button, "Lock").filter(|lock| board.is_a_picture(*lock))
    }

    pub fn move_index_right(&mut self, board: &mut Board, preferences: &mut Preferences) {
        self.current_index = if self.current_index + 1 >= self.values.len() { 0 } else { self.current_index + 1 };
        self.keep_the_value(board, preferences);
    }

    pub fn move_index_left(&mut self, board: &mut Board, preferences: &mut Preferences) {
        self.current_index = self.current_index.checked_sub(1).unwrap_or(self.values.len().saturating_sub(1));
        self.keep_the_value(board, preferences);
    }

    fn keep_the_value(&self, board: &mut Board, preferences: &mut Preferences) {
        self.write_the_value(board);
        preferences.insert(self.preference.clone(), self.current_index as i32);
    }
}
