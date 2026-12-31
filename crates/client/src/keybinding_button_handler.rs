use sf_game::Preferences;
use sf_incontrol::{
    CharacterActions, Input, InputManager, InputType, KEY_LIST, Key, KeybindingInfo, Mouse, PlayerActions,
    reset_keybindings, save_keybinding,
};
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

pub struct ActivePlayers<'a> {
    pub manager: &'a mut InputManager,
    pub all: Vec<&'a mut CharacterActions>,
}

impl ActivePlayers<'_> {
    pub fn set_keybinding(
        &mut self,
        action: PlayerActions,
        key: KeybindingInfo,
        alt_key: bool,
        preferences: &mut Preferences,
    ) {
        let Self { manager, all } = self;
        match all.iter_mut().find(|own| own.input_type(manager) == InputType::Keyboard) {
            Some(own) => own.rebind_action(action, key, alt_key, preferences, manager),
            None => save_keybinding(action, key, alt_key, preferences),
        }
    }

    pub fn reset_bindings(&mut self, preferences: &mut Preferences) {
        let Self { manager, all } = self;
        reset_keybindings(preferences);
        for own in all {
            if own.input_type(manager) == InputType::Keyboard {
                own.reset_keybindings_and_clear(preferences, manager);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeybindingButtonHandler {
    pub element: usize,
    pub waiting_for_input: bool,
    pub(crate) wants_a_reset: bool,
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
            wants_a_reset: false,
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
    pub(crate) fn update_the_keybindings(&mut self, input: &impl Input, players: &mut ActivePlayers) {
        let KeybindingButtonHandler { waiting_for_input, action, alt_key, .. } = self.keybindings;
        if waiting_for_input && let Some(key) = get_input(input) {
            players.set_keybinding(action, key, alt_key, &mut self.preferences);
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

    pub fn reset_bindings(&mut self, players: &mut ActivePlayers) {
        players.reset_bindings(&mut self.preferences);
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

#[cfg(test)]
mod tests {
    use sf_game::Preferences;
    use sf_incontrol::{ACTION_PREFS, CharacterActions, InputManager, Key, KeybindingInfo, Mouse, Platform};

    use super::{ACTIONS, ActivePlayers};
    use crate::answers::{compare, list};

    #[test]
    fn new_keys_reach_whoever_plays_as_in_the_game() {
        const KEYS: [Key; 5] = [Key::J, Key::Shift, Key::UpArrow, Key::W, Key::Space];
        const BUTTONS: [Mouse; 3] = [Mouse::LeftButton, Mouse::RightButton, Mouse::MiddleButton];
        compare("KeybindingButtonHandler.SetKeybinding", |dice, answers| {
            dice.roll(1_000_000);
            let mut manager = InputManager::not_set_up(Platform::new("Nothing", 0));
            let mut preferences = Preferences::new();
            let none = Preferences::new();
            let all = dice.some(0, 3, |_, _| ());
            let all = all.into_iter().filter_map(|()| match dice.roll(5) {
                0 => None,
                1 => Some(CharacterActions::create_with_controller_bindings(&mut manager)),
                2 => Some(CharacterActions::create_with_any_bindings(&none, &mut manager)),
                _ => Some(CharacterActions::create_with_key_board_mouse_bindings(&none, &mut manager)),
            });
            let mut all: Vec<CharacterActions> = all.collect();
            for _ in 0..6 {
                let mut players = ActivePlayers { manager: &mut manager, all: all.iter_mut().collect() };
                if dice.one_in(5) {
                    players.reset_bindings(&mut preferences);
                } else {
                    let action = ACTIONS[dice.roll(8) as usize];
                    let key = if dice.one_in(3) {
                        KeybindingInfo::Mouse(dice.of(&BUTTONS))
                    } else {
                        KeybindingInfo::Key(dice.of(&KEYS))
                    };
                    players.set_keybinding(action, key, dice.chance(), &mut preferences);
                }
                let kept = ACTION_PREFS.iter().flat_map(|pref| [(*pref).to_owned(), format!("{pref}_Alt")]);
                let kept = kept.map(|pref| preferences.get(&pref).map_or("nothing".into(), i32::to_string));
                answers.say(list(kept));
                for action in all.iter().flat_map(|own| own.set(&manager).actions()) {
                    let names: Vec<String> = action.bindings().iter().map(|own| own.source.name(None)).collect();
                    answers.say(format_args!("{} {}", action.name, names.join("|")));
                }
            }
        });
    }
}
