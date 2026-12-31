use std::collections::BTreeMap;

use crate::{
    ActionIndex, BindingSourceType, Directions, Input, InputControlType, InputManager, KEY_LIST, Key, KeyCode, KeyInfo,
    KeybindingInfo, Mouse, PlayerAction, PlayerActionSet, PlayerActionSetId, PlayerTwoAxisAction, TwoAxisActionIndex,
};

pub type PlayerPrefs = BTreeMap<String, i32>;

const ALT_MOD: &str = "_Alt";
const UP_KEY: &str = "Key:Up";
const DOWN_KEY: &str = "Key:Down";
const LEFT_KEY: &str = "Key:Left";
const RIGHT_KEY: &str = "Key:Right";
const THROW_KEY: &str = "Key:Throw";
const PUNCH_KEY: &str = "Key:PunchOrFire";
const BLOCK_KEY: &str = "Key:Block";
const JUMP_KEY: &str = "Key:Jump";
pub const ACTION_PREFS: [&str; 8] = [UP_KEY, DOWN_KEY, LEFT_KEY, RIGHT_KEY, THROW_KEY, PUNCH_KEY, BLOCK_KEY, JUMP_KEY];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputType {
    Controller,
    Keyboard,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerActions {
    Up,
    Down,
    Left,
    Right,
    Throw,
    Attack,
    Block,
    Jump,
}

impl PlayerActions {
    fn pref(self) -> &'static str {
        match self {
            Self::Up => UP_KEY,
            Self::Down => DOWN_KEY,
            Self::Left => LEFT_KEY,
            Self::Right => RIGHT_KEY,
            Self::Throw => THROW_KEY,
            Self::Attack => PUNCH_KEY,
            Self::Block => BLOCK_KEY,
            Self::Jump => JUMP_KEY,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CharacterActions {
    set: PlayerActionSetId,
    left: ActionIndex,
    right: ActionIndex,
    up: ActionIndex,
    down: ActionIndex,
    aim_left: ActionIndex,
    aim_right: ActionIndex,
    aim_up: ActionIndex,
    aim_down: ActionIndex,
    jump: ActionIndex,
    jump2: ActionIndex,
    punch_or_fire: ActionIndex,
    punch_or_fire_with_key_board: ActionIndex,
    block: ActionIndex,
    throw: ActionIndex,
    movement: TwoAxisActionIndex,
    aiming: TwoAxisActionIndex,
    input_type: InputType,
}

fn default_keybinding(pref: &str) -> Option<KeybindingInfo> {
    let (pref, is_alt) = pref.strip_suffix(ALT_MOD).map_or((pref, false), |pref| (pref, true));
    let (first, alt) = match pref {
        UP_KEY | JUMP_KEY => (KeybindingInfo::Key(Key::W), Key::UpArrow),
        DOWN_KEY => (KeybindingInfo::Key(Key::S), Key::DownArrow),
        LEFT_KEY => (KeybindingInfo::Key(Key::A), Key::LeftArrow),
        RIGHT_KEY => (KeybindingInfo::Key(Key::D), Key::RightArrow),
        THROW_KEY => (KeybindingInfo::Key(Key::F), Key::B),
        PUNCH_KEY => (KeybindingInfo::Mouse(Mouse::LeftButton), Key::C),
        BLOCK_KEY => (KeybindingInfo::Mouse(Mouse::RightButton), Key::V),
        _ => return None,
    };
    Some(if is_alt { KeybindingInfo::Key(alt) } else { first })
}

pub fn get_keybinding(pref: &str, player_prefs: &PlayerPrefs) -> Option<KeybindingInfo> {
    let own = player_prefs.get(pref).and_then(|number| KeybindingInfo::from_player_pref(*number));
    own.or_else(|| default_keybinding(pref))
}

/// The game also looks a mouse button up in its list of keys, so the left button counts as Shift.
fn key_info_of(pref: &str, player_prefs: &PlayerPrefs) -> Option<&'static KeyInfo> {
    get_keybinding(pref, player_prefs).map(|keybinding| &KEY_LIST[keybinding.number()])
}

pub fn is_keybind_pressed(pref: &str, player_prefs: &PlayerPrefs, input: &impl Input) -> bool {
    key_info_of(pref, player_prefs).is_some_and(|info| info.is_pressed(input))
}

fn is_pref_any_of_keys(key_codes: &[KeyCode], pref: &str, player_prefs: &PlayerPrefs) -> bool {
    let info = key_info_of(pref, player_prefs);
    info.is_some_and(|info| info.key_codes.iter().any(|key_code| key_codes.contains(key_code)))
}

pub fn is_any_keybind_pressed(ignore_keys: &[KeyCode], player_prefs: &PlayerPrefs, input: &impl Input) -> bool {
    let mut prefs = ACTION_PREFS.iter().filter(|pref| !is_pref_any_of_keys(ignore_keys, pref, player_prefs));
    prefs.any(|pref| {
        is_keybind_pressed(pref, player_prefs, input)
            || is_keybind_pressed(&format!("{pref}{ALT_MOD}"), player_prefs, input)
    })
}

pub fn get_keybinding_string(pref: &str, player_prefs: &PlayerPrefs) -> String {
    get_keybinding(pref, player_prefs).map_or_else(String::new, KeybindingInfo::name)
}

fn update_key_in_pref(pref: &str, key: KeybindingInfo, alt_key: bool, player_prefs: &mut PlayerPrefs) {
    let alt = if alt_key { ALT_MOD } else { "" };
    player_prefs.insert(format!("{pref}{alt}"), key.to_player_pref());
}

pub fn save_keybinding(action: PlayerActions, key: KeybindingInfo, alt_key: bool, player_prefs: &mut PlayerPrefs) {
    update_key_in_pref(action.pref(), key, alt_key, player_prefs);
}

pub fn reset_keybindings(player_prefs: &mut PlayerPrefs) {
    player_prefs.retain(|pref, _| !ACTION_PREFS.contains(&pref.strip_suffix(ALT_MOD).unwrap_or(pref)));
}

fn setup_binds(pref: &str, action: &mut PlayerAction, player_prefs: &PlayerPrefs) {
    for pref in [pref, &format!("{pref}{ALT_MOD}")] {
        if let Some(keybinding) = get_keybinding(pref, player_prefs) {
            action.add_default_binding(keybinding);
        }
    }
}

impl CharacterActions {
    fn new(input_type: InputType, manager: &mut InputManager) -> Self {
        let mut set = PlayerActionSet::default();
        let mut create = |name| set.create_player_action(name, manager);
        let [left, right, up, down] = ["Move Left", "Move Right", "Move Up", "Move Down"].map(&mut create);
        let [jump, jump2] = ["Jump", "Jump2"].map(&mut create);
        let [punch_or_fire_with_key_board, punch_or_fire] = ["PunchWithKeyBoard", "Fire"].map(&mut create);
        let [block, throw] = ["Block", "Throw"].map(&mut create);
        let [aim_left, aim_right, aim_up, aim_down] = ["AimLeft", "AimRight", "AimUp", "AimDown"].map(&mut create);
        let [movement, aiming] = [[left, right, down, up], [aim_left, aim_right, aim_down, aim_up]].map(
            |[negative_x, positive_x, negative_y, positive_y]| {
                set.create_two_axis_player_action(Directions { negative_x, positive_x, negative_y, positive_y })
            },
        );
        Self {
            set: manager.attach_player_action_set(set),
            left,
            right,
            up,
            down,
            aim_left,
            aim_right,
            aim_up,
            aim_down,
            jump,
            jump2,
            punch_or_fire,
            punch_or_fire_with_key_board,
            block,
            throw,
            movement,
            aiming,
            input_type,
        }
    }

    pub fn create_with_controller_bindings(manager: &mut InputManager) -> Self {
        let actions = Self::new(InputType::Controller, manager);
        actions.add_controller_bindings(manager);
        actions
    }

    pub fn create_with_key_board_mouse_bindings(player_prefs: &PlayerPrefs, manager: &mut InputManager) -> Self {
        let actions = Self::new(InputType::Keyboard, manager);
        actions.setup_keyboard_binds(player_prefs, manager);
        actions.add_aim_bindings(manager);
        actions
    }

    pub fn create_with_any_bindings(player_prefs: &PlayerPrefs, manager: &mut InputManager) -> Self {
        let actions = Self::new(InputType::Any, manager);
        actions.add_controller_bindings(manager);
        actions.setup_keyboard_binds(player_prefs, manager);
        actions.set_mut(manager).action_mut(actions.punch_or_fire).add_default_binding(Mouse::LeftButton);
        actions.set_mut(manager).action_mut(actions.punch_or_fire).add_default_binding(Key::C);
        actions.set_mut(manager).action_mut(actions.punch_or_fire_with_key_board).add_default_binding(Key::C);
        actions.add_aim_bindings(manager);
        actions
    }

    pub fn create_with_keys(keys: &[(PlayerActions, Key)], manager: &mut InputManager) -> Self {
        let actions = Self::new(InputType::Controller, manager);
        for (action, key) in keys {
            let action = actions.action_of(*action);
            actions.set_mut(manager).action_mut(action).add_default_binding(*key);
        }
        actions
    }

    fn action_of(&self, action: PlayerActions) -> ActionIndex {
        match action {
            PlayerActions::Up => self.up,
            PlayerActions::Down => self.down,
            PlayerActions::Left => self.left,
            PlayerActions::Right => self.right,
            PlayerActions::Throw => self.throw,
            PlayerActions::Attack => self.punch_or_fire,
            PlayerActions::Block => self.block,
            PlayerActions::Jump => self.jump,
        }
    }

    pub fn remove_keys(&self, keys: &[(PlayerActions, Key)], manager: &mut InputManager) {
        for (_, key) in keys {
            self.set_mut(manager).remove_binding(&(*key).into());
        }
    }

    fn setup_keyboard_binds(&self, player_prefs: &PlayerPrefs, manager: &mut InputManager) {
        let set = self.set_mut(manager);
        for (pref, action) in self.keyboard_actions() {
            setup_binds(pref, set.action_mut(action), player_prefs);
        }
    }

    fn keyboard_actions(&self) -> [(&'static str, ActionIndex); 8] {
        [
            (LEFT_KEY, self.left),
            (RIGHT_KEY, self.right),
            (UP_KEY, self.up),
            (DOWN_KEY, self.down),
            (JUMP_KEY, self.jump),
            (BLOCK_KEY, self.block),
            (THROW_KEY, self.throw),
            (PUNCH_KEY, self.punch_or_fire),
        ]
    }

    fn add_aim_bindings(&self, manager: &mut InputManager) {
        let set = self.set_mut(manager);
        for (action, mouse, key) in [
            (self.aim_down, Mouse::NegativeY, Key::S),
            (self.aim_left, Mouse::NegativeX, Key::A),
            (self.aim_right, Mouse::PositiveX, Key::D),
            (self.aim_up, Mouse::PositiveY, Key::W),
        ] {
            set.action_mut(action).add_default_binding(mouse);
            set.action_mut(action).add_default_binding(key);
        }
    }

    fn controller_bindings(&self) -> [(ActionIndex, &'static [InputControlType]); 12] {
        use InputControlType::{
            Action1, Action3, Action4, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickDown, LeftStickLeft,
            LeftStickRight, LeftStickUp, LeftTrigger, RightStickDown, RightStickLeft, RightStickRight, RightStickUp,
            RightTrigger,
        };
        [
            (self.left, &[LeftStickLeft, DPadLeft]),
            (self.right, &[LeftStickRight, DPadRight]),
            (self.up, &[LeftStickUp, DPadUp]),
            (self.down, &[LeftStickDown, DPadDown]),
            (self.jump, &[Action1, LeftBumper]),
            (self.block, &[LeftTrigger]),
            (self.throw, &[Action4]),
            (self.punch_or_fire, &[RightTrigger, Action3]),
            (self.aim_down, &[RightStickDown]),
            (self.aim_left, &[RightStickLeft]),
            (self.aim_right, &[RightStickRight]),
            (self.aim_up, &[RightStickUp]),
        ]
    }

    fn add_controller_bindings(&self, manager: &mut InputManager) {
        let set = self.set_mut(manager);
        for (action, controls) in self.controller_bindings() {
            for control in controls {
                set.action_mut(action).add_default_binding(*control);
            }
        }
    }

    pub fn rebind_action(
        &mut self,
        action: PlayerActions,
        key: KeybindingInfo,
        alt_key: bool,
        player_prefs: &mut PlayerPrefs,
        manager: &mut InputManager,
    ) {
        match action {
            PlayerActions::Up | PlayerActions::Jump => {
                self.rebind(UP_KEY, self.up, key, alt_key, player_prefs, manager);
                self.rebind(JUMP_KEY, self.jump, key, alt_key, player_prefs, manager);
            }
            PlayerActions::Down => self.rebind(DOWN_KEY, self.down, key, alt_key, player_prefs, manager),
            PlayerActions::Left => self.rebind(LEFT_KEY, self.left, key, alt_key, player_prefs, manager),
            PlayerActions::Right => self.rebind(RIGHT_KEY, self.right, key, alt_key, player_prefs, manager),
            PlayerActions::Throw => self.rebind(THROW_KEY, self.throw, key, alt_key, player_prefs, manager),
            PlayerActions::Attack => self.rebind(PUNCH_KEY, self.punch_or_fire, key, alt_key, player_prefs, manager),
            PlayerActions::Block => self.rebind(BLOCK_KEY, self.block, key, alt_key, player_prefs, manager),
        }
        if !matches!(action, PlayerActions::Throw | PlayerActions::Attack | PlayerActions::Block) {
            let (negative_x, positive_x, negative_y, positive_y) = (self.left, self.right, self.down, self.up);
            let directions = Directions { negative_x, positive_x, negative_y, positive_y };
            self.movement = self.set_mut(manager).create_two_axis_player_action(directions);
        }
    }

    fn rebind(
        &self,
        pref: &str,
        index: ActionIndex,
        key: KeybindingInfo,
        alt_key: bool,
        player_prefs: &mut PlayerPrefs,
        manager: &mut InputManager,
    ) {
        let action = self.set_mut(manager).action_mut(index);
        action.clear_bindings();
        update_key_in_pref(pref, key, alt_key, player_prefs);
        setup_binds(pref, action, player_prefs);
        for control in self.controller_bindings().iter().filter(|(own, _)| *own == index).flat_map(|(_, own)| *own) {
            action.add_default_binding(*control);
        }
    }

    pub fn reset_keybindings_and_clear(&self, player_prefs: &mut PlayerPrefs, manager: &mut InputManager) {
        reset_keybindings(player_prefs);
        for (_, action) in self.keyboard_actions() {
            self.set_mut(manager).action_mut(action).clear_bindings();
        }
        self.setup_keyboard_binds(player_prefs, manager);
        if self.input_type != InputType::Keyboard {
            self.add_controller_bindings(manager);
        }
    }

    pub fn set<'a>(&self, manager: &'a InputManager) -> &'a PlayerActionSet {
        manager.player_action_set(self.set).expect("the actions were not destroyed")
    }

    pub fn set_mut<'a>(&self, manager: &'a mut InputManager) -> &'a mut PlayerActionSet {
        manager.player_action_set_mut(self.set).expect("the actions were not destroyed")
    }

    pub fn destroy(self, manager: &mut InputManager) {
        manager.detach_player_action_set(self.set);
    }

    pub fn input_type(&self, manager: &InputManager) -> InputType {
        use BindingSourceType::{DeviceBindingSource, UnknownDeviceBindingSource};
        match (self.input_type, self.set(manager).last_input.input_type) {
            (InputType::Any, DeviceBindingSource | UnknownDeviceBindingSource) => InputType::Controller,
            (InputType::Any, _) => InputType::Keyboard,
            (own, _) => own,
        }
    }

    pub fn movement<'a>(&self, manager: &'a InputManager) -> &'a PlayerTwoAxisAction {
        self.set(manager).two_axis_action(self.movement)
    }

    pub fn aiming<'a>(&self, manager: &'a InputManager) -> &'a PlayerTwoAxisAction {
        self.set(manager).two_axis_action(self.aiming)
    }

    pub fn jump_was_pressed(&self, manager: &InputManager) -> bool {
        let set = self.set(manager);
        set.action(self.jump).was_pressed() || set.action(self.jump2).was_pressed()
    }

    pub fn punch_or_fire<'a>(&self, manager: &'a InputManager) -> &'a PlayerAction {
        self.set(manager).action(self.punch_or_fire)
    }

    pub fn punch_or_fire_with_key_board<'a>(&self, manager: &'a InputManager) -> &'a PlayerAction {
        self.set(manager).action(self.punch_or_fire_with_key_board)
    }

    pub fn block<'a>(&self, manager: &'a InputManager) -> &'a PlayerAction {
        self.set(manager).action(self.block)
    }

    pub fn throw<'a>(&self, manager: &'a InputManager) -> &'a PlayerAction {
        self.set(manager).action(self.throw)
    }
}
