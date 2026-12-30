use sf_maps::draw::Arrow;

use crate::pause_manager::{PauseManager, Request};
use crate::select_me::Selection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrowHandler {
    pub element: usize,
    both_arrows: usize,
    right: bool,
    last_options_button: Option<usize>,
}

impl ArrowHandler {
    pub fn new(&Arrow { element, both_arrows, right }: &Arrow) -> Self {
        Self { element, both_arrows, right, last_options_button: None }
    }
}

impl PauseManager {
    pub(crate) fn update_the_arrow(&mut self, index: usize) {
        let ArrowHandler { element, both_arrows, right, last_options_button } = self.arrows[index];
        let selected = self.event_system.current_selected();
        let options_button = self.options_buttons.iter().position(|own| Some(own.button) == selected);
        if let Some(last) = last_options_button.filter(|_| right) {
            let first_child = self.board.children(self.options_buttons[last].button).next();
            if let Some(child) = first_child {
                self.board.hold_at(both_arrows, self.board.world_position(child));
            }
        }
        self.arrows[index].last_options_button = options_button.or(last_options_button);
        if selected == Some(element) {
            self.since_transition = 0.0;
            self.event_system.set_selected(&mut self.board, None);
            self.selections.push(Selection::Arrow(index));
        }
    }

    pub(crate) fn go_back_from_the_arrow(&mut self, index: usize) {
        let ArrowHandler { element, right, last_options_button, .. } = self.arrows[index];
        let Some(last) = last_options_button else { return };
        self.event_system.set_selected(&mut self.board, Some(self.options_buttons[last].button));
        let options_button = &mut self.options_buttons[last];
        if options_button.locked {
            return;
        }
        if right {
            options_button.move_index_right(&mut self.board, &mut self.preferences);
        } else {
            options_button.move_index_left(&mut self.board, &mut self.preferences);
        }
        self.requests.push(Request::CheckOptions);
        self.board.play(element);
    }
}
