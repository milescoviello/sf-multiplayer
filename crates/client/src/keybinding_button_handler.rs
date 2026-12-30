use sf_game::Preferences;
use sf_incontrol::{Input, KEY_LIST, Key, KeybindingInfo, Mouse, PlayerActions, reset_keybindings, save_keybinding};
use sf_maps::draw::Keybindings;

use crate::board::Board;
use crate::keybinding_text::KeybindingText;
use crate::pause_manager::PauseManager;

const ACTIONS: [PlayerActions; 8] = [
    PlayerActions::Up,
    PlayerActions::Down,
    PlayerActions::Left,
    PlayerActions::Right,
    PlayerActions::Throw,
    PlayerActions::Attack,
    PlayerActions::Block,
    PlayerActions::Jump,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeybindingButtonHandler {
    pub element: usize,
    pub waiting_for_input: bool,
    pub(crate) keybind_hud: usize,
    waiting_hud: usize,
    texts: Vec<KeybindingText>,
    action: PlayerActions,
    alt_key: bool,
}

impl KeybindingButtonHandler {
    pub fn new(own: &Keybindings) -> Self {
        let texts = own
            .texts
            .iter()
            .map(|(element, keybinding)| KeybindingText { element: *element, keybinding: keybinding.clone() });
        Self {
            element: own.handler,
            waiting_for_input: false,
            keybind_hud: own.keybind_hud,
            waiting_hud: own.waiting_hud,
            texts: texts.collect(),
            action: PlayerActions::Up,
            alt_key: false,
        }
    }

    pub(crate) fn update_texts(&self, board: &mut Board, preferences: &Preferences) {
        for text in &self.texts {
            text.update_text(board, preferences);
        }
    }
}

impl PauseManager {
    pub(crate) fn update_the_keybindings(&mut self, input: &impl Input) {
        let KeybindingButtonHandler { waiting_for_input, action, alt_key, .. } = self.keybindings;
        if waiting_for_input && let Some(key) = get_input(input) {
            save_keybinding(action, key, alt_key, &mut self.preferences);
            self.exit_waiting_state();
        }
    }

    pub(crate) fn exit_waiting_state(&mut self) {
        self.keybindings.waiting_for_input = false;
        self.set_active(self.keybindings.keybind_hud, true);
        self.set_active(self.keybindings.waiting_hud, false);
    }

    pub fn setup_action(&mut self, action: i32, alt: bool) {
        let Some(action) = usize::try_from(action).ok().and_then(|action| ACTIONS.get(action)) else { return };
        self.keybindings.alt_key = alt;
        self.keybindings.waiting_for_input = true;
        self.keybindings.action = *action;
        self.set_active(self.keybindings.keybind_hud, false);
        self.set_active(self.keybindings.waiting_hud, true);
    }

    pub fn reset_bindings(&mut self) {
        reset_keybindings(&mut self.preferences);
        if self.board.is_seen(self.keybindings.keybind_hud) {
            self.keybindings.update_texts(&mut self.board, &self.preferences);
        }
    }
}

fn get_input(input: &impl Input) -> Option<KeybindingInfo> {
    const MOUSE_BUTTONS: usize = 9;
    const BUTTONS_BEFORE_THE_WHEEL: usize = 3;
    const PLACES_OF_THE_WHEEL: usize = 6;
    let is_free = |key: Key| !matches!(key, Key::Escape | Key::Return);
    let key = KEY_LIST.iter().find(|info| is_free(info.key) && info.is_pressed(input));
    key.map(|info| KeybindingInfo::Key(info.key)).or_else(|| {
        let button = (0..MOUSE_BUTTONS).find(|button| input.mouse_button(*button))?;
        let place = button + 1 + if button < BUTTONS_BEFORE_THE_WHEEL { 0 } else { PLACES_OF_THE_WHEEL };
        Mouse::ALL.get(place).map(|mouse| KeybindingInfo::Mouse(*mouse))
    })
}
