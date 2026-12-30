use sf_incontrol::{InputControlType, InputDevice};

use crate::event_system::set_selected;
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

impl From<&InputDevice> for Pad {
    fn from(device: &InputDevice) -> Self {
        let action2 = device.get_control(InputControlType::Action2);
        let tilt = |stick: sf_incontrol::Vector2| glam::Vec2::new(stick.x, stick.y);
        Self {
            command_was_pressed: device.command_was_pressed(),
            action2_was_pressed: action2.is_some_and(|button| button.was_pressed()),
            any_button: device.any_button_is_pressed(),
            left_stick: tilt(device.left_stick.value()),
            right_stick: tilt(device.right_stick.value()),
        }
    }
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
        set_selected(self, None);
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
