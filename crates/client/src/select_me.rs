use crate::pause_manager::PauseManager;

const LONGEST_TRANSITION: f32 = 0.5;
const TILTED: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub command_was_pressed: bool,
    pub action2_was_pressed: bool,
    pub any_button: bool,
    pub left_stick: glam::Vec2,
    pub right_stick: glam::Vec2,
}

impl Pad {
    fn is_in_use(&self) -> bool {
        self.any_button || self.left_stick.length() > TILTED || self.right_stick.length() > TILTED
    }
}

impl PauseManager {
    pub(crate) fn update_select_me(&mut self, element: usize, devices: &[Pad]) {
        if self.since_transition <= LONGEST_TRANSITION
            || !self.check_usable(element)
            || !self.is_paused
            || self.event_system.current_selected().is_some()
        {
            return;
        }
        for _ in devices.iter().filter(|device| device.is_in_use()) {
            self.select(element);
            self.used_keyboard = false;
        }
    }

    pub(crate) fn select(&mut self, element: usize) {
        self.since_transition = 0.0;
        self.event_system.set_selected(&mut self.board, None);
        self.selections.push(Selection::SelectMe(element));
    }

    fn check_usable(&self, element: usize) -> bool {
        match self.board.name(element) {
            "OptionsButton" => self.is_in_options_menu && !self.is_map_selection_active,
            "Play" => !self.is_in_options_menu && !self.is_map_selection_active,
            "BackButtonMap" => self.is_map_selection_active,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    SelectMe(usize),
    Arrow(usize),
}
