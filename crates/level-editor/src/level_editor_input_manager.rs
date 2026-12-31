use sf_incontrol::KeyCode;

use crate::action::Action;
use crate::input::Input;

const LEFT: i32 = 0;
const RIGHT: i32 = 1;

#[derive(Clone, Debug)]
pub struct LevelEditorInputManager {
    can_use_keyboard: bool,
    can_use_mouse: bool,
    on_input_state_changed: Vec<Action>,
}

impl Default for LevelEditorInputManager {
    fn default() -> Self {
        Self { can_use_keyboard: true, can_use_mouse: true, on_input_state_changed: vec![] }
    }
}

impl LevelEditorInputManager {
    pub fn can_use_mouse(&self) -> bool {
        self.can_use_mouse
    }

    pub fn can_use_keyboard(&self) -> bool {
        self.can_use_keyboard
    }

    pub fn destruct(&mut self) {
        self.on_input_state_changed.clear();
    }

    pub fn add_on_input_state_changed_action(&mut self, action: Action) {
        self.on_input_state_changed.push(action);
    }

    #[must_use]
    pub fn set_new_input_state(&mut self, can_use_mouse: bool, can_use_keyboard: bool) -> Vec<Action> {
        self.can_use_mouse = can_use_mouse;
        self.can_use_keyboard = can_use_keyboard;
        self.on_input_state_changed.clone()
    }

    #[must_use]
    pub fn set_new_keyboard_input_state(&mut self, can_use_keyboard: bool) -> Vec<Action> {
        self.set_new_input_state(self.can_use_mouse, can_use_keyboard)
    }

    #[must_use]
    pub fn set_new_mouse_input_state(&mut self, can_use_mouse: bool) -> Vec<Action> {
        self.set_new_input_state(can_use_mouse, self.can_use_keyboard)
    }

    pub fn did_press_space(&self, input: &impl Input) -> bool {
        input.key_down(KeyCode::Space) && self.can_use_keyboard
    }

    pub fn did_press_escape(input: &impl Input) -> bool {
        input.key_down(KeyCode::Escape)
    }

    pub fn did_press_flip(&self, input: &impl Input) -> bool {
        input.key_down(KeyCode::F) && self.can_use_mouse
    }

    pub fn did_press_rotate(&self, input: &impl Input) -> bool {
        input.key_down(KeyCode::R) && self.can_use_mouse
    }

    pub fn did_released_mouse(&self, input: &impl Input) -> bool {
        input.mouse_button_up(LEFT) && self.can_use_mouse
    }

    pub fn is_holding_place(&self, input: &impl Input) -> bool {
        input.mouse_button(LEFT) && self.can_use_mouse
    }

    pub fn did_click_place(&self, input: &impl Input) -> bool {
        input.mouse_button_down(LEFT) && self.can_use_mouse
    }

    pub fn did_click_delete(&self, input: &impl Input) -> bool {
        input.mouse_button_down(RIGHT) && self.can_use_mouse
    }

    pub fn is_holding_delete(&self, input: &impl Input) -> bool {
        input.mouse_button(RIGHT) && self.can_use_mouse
    }
}
