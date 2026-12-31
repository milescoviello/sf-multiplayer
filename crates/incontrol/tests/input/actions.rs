use std::fmt::Write;

use sf_incontrol::{
    ACTION_PREFS, ActionIndex, BindingChange, BindingListenOptions, BindingSource, BindingSourceType, CharacterActions,
    DeviceId, Directions, FoundBinding, InputControlType, InputManager, InputRange, KEY_LIST, Key, KeyCode, KeyCombo,
    KeybindingInfo, Mouse, OneAxisActionIndex, PlayerActionSet, PlayerActionSetId, PlayerActions, PlayerPrefs,
    TwoAxisActionIndex, TwoAxisInputControl, UnknownDeviceControl, get_keybinding_string, is_any_keybind_pressed,
    is_keybind_pressed, save_keybinding,
};

use crate::desk::{Desk, Dice, ask_the_pads, bits, record, windows, yes};

const FRAMES_BETWEEN_CHANGES: usize = 7;
const FRAMES_BETWEEN_LISTENING: usize = 15;
const PLAYER_ACTIONS: [PlayerActions; 8] = [
    PlayerActions::Up,
    PlayerActions::Down,
    PlayerActions::Left,
    PlayerActions::Right,
    PlayerActions::Throw,
    PlayerActions::Attack,
    PlayerActions::Block,
    PlayerActions::Jump,
];

struct Trial {
    set: PlayerActionSetId,
    own: [ActionIndex; 4],
    one: OneAxisActionIndex,
    two: TwoAxisActionIndex,
}

impl Trial {
    fn new(manager: &mut InputManager) -> Self {
        let mut set = PlayerActionSet::default();
        let own = ["A", "B", "C", "D"].map(|name| set.create_player_action(name, manager));
        let one = set.create_one_axis_player_action(own[0], own[1]);
        let [negative_x, positive_x, negative_y, positive_y] = own;
        let two = set.create_two_axis_player_action(Directions { negative_x, positive_x, negative_y, positive_y });
        Self { set: manager.attach_player_action_set(set), own, one, two }
    }
}

fn a_key(dice: &mut Dice) -> Key {
    KEY_LIST[1 + dice.roll(110)].key
}

fn a_mouse(dice: &mut Dice) -> Mouse {
    Mouse::ALL[1 + dice.roll(15)]
}

fn a_keybinding(dice: &mut Dice) -> KeybindingInfo {
    if dice.roll(3) == 0 { KeybindingInfo::Mouse(a_mouse(dice)) } else { KeybindingInfo::Key(a_key(dice)) }
}

fn a_control(dice: &mut Dice, first: InputControlType, count: usize) -> InputControlType {
    let index = dice.roll(count);
    InputControlType::numbered(first, count).nth(index).expect("a control")
}

fn a_binding(dice: &mut Dice) -> BindingSource {
    use InputControlType::{Analog0, Back, Button0, Command, LeftStickUp};
    match dice.roll(6) {
        0 | 1 => {
            let groups = [(LeftStickUp, 30), (Back, 11), (Command, 7), (Analog0, 20), (Button0, 20)];
            let (first, count) = groups[dice.roll(groups.len())];
            BindingSource::Device(a_control(dice, first, count))
        }
        2 => {
            let keys: Vec<Key> = (0..=dice.roll(2)).map(|_| a_key(dice)).collect();
            let combo = KeyCombo::with(&keys);
            let is_whole = dice.roll(2) == 0;
            BindingSource::Key(if is_whole { combo } else { combo.and_not(&[KEY_LIST[1 + dice.roll(12)].key]) })
        }
        3 => BindingSource::Mouse(a_mouse(dice)),
        kind => {
            let control = a_control(dice, if kind == 4 { Analog0 } else { Button0 }, 20);
            let ranges = [InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_MINUS_ONE];
            let source_range = ranges[dice.roll(ranges.len())];
            BindingSource::UnknownDevice(UnknownDeviceControl { control, source_range })
        }
    }
}

fn listen_options(dice: &mut Dice) -> BindingListenOptions {
    BindingListenOptions {
        include_controllers: dice.roll(4) != 0,
        include_unknown_controllers: dice.roll(4) != 0,
        include_non_standard_controls: dice.roll(2) == 0,
        include_mouse_buttons: dice.roll(4) != 0,
        include_keys: dice.roll(4) != 0,
        include_modifiers_as_first_class_keys: dice.roll(2) == 0,
        max_allowed_bindings: dice.roll(4),
        max_allowed_bindings_per_type: dice.roll(3),
        allow_duplicate_bindings_per_set: dice.roll(2) == 0,
        unset_duplicate_bindings_on_set: dice.roll(2) == 0,
        reject_redundant_bindings: dice.roll(2) == 0,
        on_binding_found: Some(|_, found| {
            let is_escape = *found == BindingSource::from(Key::Escape);
            if is_escape { FoundBinding::Ignore } else { FoundBinding::Take }
        }),
        replace_binding: None,
    }
}

struct Table {
    manager: InputManager,
    player_prefs: PlayerPrefs,
    players: [CharacterActions; 3],
    trial: Trial,
    saved: String,
}

fn create(kind: usize, player_prefs: &PlayerPrefs, manager: &mut InputManager) -> CharacterActions {
    match kind {
        0 => CharacterActions::create_with_controller_bindings(manager),
        1 => CharacterActions::create_with_key_board_mouse_bindings(player_prefs, manager),
        _ => CharacterActions::create_with_any_bindings(player_prefs, manager),
    }
}

impl Table {
    fn new(desk: &Desk) -> Self {
        let mut manager = InputManager::new(windows(), desk);
        let player_prefs = PlayerPrefs::new();
        let players = [0, 1, 2].map(|kind| create(kind, &player_prefs, &mut manager));
        let trial = Trial::new(&mut manager);
        Self { manager, player_prefs, players, trial, saved: String::new() }
    }

    fn a_device(&self, dice: &mut Dice) -> Option<DeviceId> {
        let index = dice.roll(self.manager.devices().count() + 1);
        self.manager.devices().nth(index).map(|device| device.id)
    }

    fn change_a_player(&mut self, what: usize, player: usize, dice: &mut Dice) {
        let Self { manager, player_prefs, players, .. } = self;
        match what {
            1 => {
                let (action, key) = (PLAYER_ACTIONS[dice.roll(8)], a_keybinding(dice));
                players[player].rebind_action(action, key, dice.roll(2) == 0, player_prefs, manager);
            }
            2 => {
                let (action, key) = (PLAYER_ACTIONS[dice.roll(8)], a_keybinding(dice));
                save_keybinding(action, key, dice.roll(2) == 0, player_prefs);
            }
            3 => players[player].reset_keybindings_and_clear(player_prefs, manager),
            4 => players[player].set_mut(manager).enabled = dice.roll(4) != 0,
            5 => {
                players[player].clone().destroy(manager);
                players[player] = create(player, player_prefs, manager);
            }
            _ => {
                let device = self.a_device(dice);
                self.players[player].set_mut(&mut self.manager).device = device;
            }
        }
    }

    fn change(&mut self, dice: &mut Dice, text: &mut String) -> std::fmt::Result {
        let (what, player, index) = (dice.roll(13), dice.roll(3), self.trial.own[dice.roll(4)]);
        let action = self.trial_set().action(index);
        let sources: Vec<BindingSource> = action.unfiltered_bindings().copied().collect();
        let before = if sources.is_empty() { None } else { Some(sources[dice.roll(sources.len())]) };
        if what < 6 {
            self.change_a_player(what, player, dice);
            return Ok(());
        }
        let visible = action.bindings().len();
        let device = if what == 12 { Some(()) } else { None };
        let inversions = device.map(|()| [dice.roll(2) == 0, dice.roll(2) == 0]);
        let device = device.and_then(|()| self.a_device(dice));
        let set = self.manager.player_action_set_mut(self.trial.set).expect("the trial's set");
        let action = set.action_mut(index);
        match (what, before) {
            (6, _) => writeln!(text, "added {}", yes(action.add_binding(a_binding(dice))))?,
            (7, _) => action.add_default_binding(a_binding(dice)),
            (8, Some(before)) if action.has_binding(&before) => action.remove_binding(&before),
            (9, _) => {
                let place = dice.roll(visible + 1);
                writeln!(text, "inserted {}", yes(action.insert_binding_at(place, a_binding(dice))))?;
            }
            (10, _) => {
                let with = a_binding(dice);
                if let Some(before) = before.filter(|_| !sources.contains(&with)) {
                    writeln!(text, "replaced {}", yes(action.replace_binding(&before, with)))?;
                }
            }
            (11, _) if dice.roll(2) == 0 => set.reset(),
            (11, _) => action.clear_bindings(),
            _ => {}
        }
        if let Some([x, y]) = inversions {
            let two = set.two_axis_action_mut(self.trial.two);
            (two.invert_x_axis, two.invert_y_axis) = (x, y);
            set.include_devices.clear();
            set.exclude_devices.clear();
            if let Some(device) = device {
                if dice.roll(2) == 0 { &mut set.include_devices } else { &mut set.exclude_devices }.push(device);
            }
        }
        Ok(())
    }

    fn listen(&mut self, desk: &mut Desk, text: &mut String) -> std::fmt::Result {
        let dice = &mut desk.dice;
        let (what, index) = (dice.roll(7), self.trial.own[dice.roll(4)]);
        let sources: Vec<BindingSource> = self.trial_set().action(index).unfiltered_bindings().copied().collect();
        let before = if sources.is_empty() { None } else { Some(sources[dice.roll(sources.len())]) };
        let set = self.manager.player_action_set_mut(self.trial.set).expect("the trial's set");
        match what {
            0 => {
                let options = listen_options(dice);
                if dice.roll(3) == 0 {
                    set.action_mut(index).listen_options = Some(options);
                } else {
                    set.listen_options = options;
                }
            }
            1 => set.stop_listening_for_binding(index),
            2 => self.manager.listen_for_binding(self.trial.set, index, before, desk),
            3 | 4 => self.manager.listen_for_binding(self.trial.set, index, None, desk),
            5 => {
                let any = dice.roll(3) == 0;
                let unknown = self.manager.devices().find(|device| !device.is_known).map(|device| device.id);
                let set = self.manager.player_action_set_mut(self.trial.set).expect("the trial's set");
                set.device = unknown.filter(|_| !any);
            }
            _ if dice.roll(2) == 0 => {
                self.saved = set.save();
                writeln!(text, "saved {}", self.saved)?;
            }
            _ => {
                let end = if dice.roll(3) == 0 { self.saved.len() / 8 * 4 } else { self.saved.len() };
                let is_whole = set.load(&self.saved[..end]).is_ok();
                assert!(!is_whole || end == self.saved.len(), "half of it was enough");
            }
        }
        Ok(())
    }

    fn note_binding_changes(&mut self, text: &mut String) -> std::fmt::Result {
        let set = self.manager.player_action_set_mut(self.trial.set).expect("the trial's set");
        for change in set.take_binding_changes() {
            let (what, index, source) = match change {
                BindingChange::Added(index, binding) => ("bound", index, binding.source),
                BindingChange::Rejected(index, source, _) => ("rejected", index, source),
            };
            writeln!(text, "{what} {} {:?}", set.action(index).name, source.binding_source_type())?;
        }
        Ok(())
    }

    fn trial_set(&self) -> &PlayerActionSet {
        self.manager.player_action_set(self.trial.set).expect("the trial's set")
    }

    fn meta(&self, device: Option<DeviceId>) -> &str {
        device.map_or("", |id| {
            self.manager.device(id).filter(|device| device.is_attached()).map_or("gone", |device| &device.meta)
        })
    }

    fn note(&self, frame: usize, desk: &Desk, text: &mut String) -> std::fmt::Result {
        let prefs = &self.player_prefs;
        let ignored = [KeyCode::LeftShift, KeyCode::RightShift, KeyCode::Tab];
        let any = [&[][..], &ignored].map(|ignored| yes(is_any_keybind_pressed(ignored, prefs, desk)));
        let listening = self.trial.own.map(|index| yes(self.trial_set().is_listening_for_binding(index)));
        let any_key = yes(self.manager.any_key_is_pressed(desk));
        writeln!(text, "{frame} {} {any_key} {}", any.join(" "), listening.join(" "))?;
        for pref in ACTION_PREFS {
            let names = [get_keybinding_string(pref, prefs), get_keybinding_string(&format!("{pref}_Alt"), prefs)];
            writeln!(text, "{} {}", names.join(" "), yes(is_keybind_pressed(pref, prefs, desk)))?;
        }
        for own in &self.players {
            self.note_a_set(own.set(&self.manager), text)?;
            let pressed = [
                own.jump_was_pressed(&self.manager),
                own.punch_or_fire(&self.manager).is_pressed(),
                own.punch_or_fire_with_key_board(&self.manager).was_pressed(),
                own.block(&self.manager).is_pressed(),
                own.throw(&self.manager).was_pressed(),
            ];
            writeln!(text, "{} {}", own.input_type(&self.manager) as u8, pressed.map(yes).join(" "))?;
            for stick in [own.movement(&self.manager), own.aiming(&self.manager)] {
                note_a_stick(stick, stick.last_input_type, text)?;
            }
        }
        self.note_a_set(self.trial_set(), text)?;
        let two = self.trial_set().two_axis_action(self.trial.two);
        note_a_stick(two, two.last_input_type, text)?;
        let one = self.trial_set().one_axis_action(self.trial.one);
        let (value, pressed) = (bits([one.value()]), yes(one.was_pressed()));
        writeln!(text, "{value} {pressed} {} {}", one.update_tick(), one.last_input_type as u8)
    }

    fn note_a_set(&self, set: &PlayerActionSet, text: &mut String) -> std::fmt::Result {
        let last = set.last_input;
        let (class, style) = (last.device_class as u8, last.device_style as u8);
        let (tick, meta) = (set.update_tick(), self.meta(set.active_device()));
        writeln!(text, "{} {} {class} {style} {tick} {meta}", last.input_type as u8, last.changed_tick)?;
        for own in set.actions() {
            let states = [own.was_pressed(), own.was_released(), own.was_repeated(), own.has_changed()];
            let (values, states) = (bits([own.value(), own.last_value()]), states.map(yes).join(" "));
            write!(text, "{} {values} {states} {}", own.name, own.update_tick())?;
            let last = own.last_input;
            let (class, style) = (last.device_class as u8, last.device_style as u8);
            write!(text, " {} {} {class} {style}", last.input_type as u8, last.changed_tick)?;
            write!(text, " {} {}", self.meta(own.active_device()), own.unfiltered_bindings().count())?;
            let device = own.device().and_then(|id| self.manager.device(id));
            for source in own.bindings().iter().map(|binding| &binding.source) {
                write!(text, "|{}/{}", source.name(device), source.device_name(device))?;
            }
            writeln!(text)?;
        }
        Ok(())
    }
}

fn note_a_stick(stick: &TwoAxisInputControl, last: BindingSourceType, text: &mut String) -> std::fmt::Result {
    let states = [stick.is_pressed(), stick.last_state(), stick.has_changed()].map(yes).join(" ");
    let value = bits([stick.value().x, stick.value().y]);
    writeln!(text, "{value} {states} {} {}", stick.update_tick(), last as u8)
}

#[test]
fn the_actions_of_a_player_are_the_ones_of_the_game() {
    let mut desk = Desk::new(88_675_123);
    let mut table = Table::new(&desk);
    let found = record("actions", |frame, text| {
        let is_calm = (700..1200).contains(&(frame % 1500));
        if is_calm {
            desk.press_one(frame);
        } else {
            desk.change(frame);
            desk.change_keys();
        }
        table.manager.options.invert_y_axis = frame % 1000 >= 900;
        if let 50 | 53 = frame % 307 {
            table.manager.set_enabled(frame % 307 == 53).expect("it is set up");
        }
        if frame.is_multiple_of(FRAMES_BETWEEN_CHANGES) {
            table.change(&mut desk.dice, text)?;
        }
        if is_calm && frame.is_multiple_of(FRAMES_BETWEEN_LISTENING) {
            table.listen(&mut desk, text)?;
        }
        ask_the_pads(&mut table.manager);
        table.manager.update_internal(&desk).expect("no device fails");
        table.note_binding_changes(text)?;
        table.note(frame, &desk, text)
    });
    let wanted: Vec<&str> = include_str!("../actions.tsv").lines().collect();
    assert_eq!(found, wanted);
}
