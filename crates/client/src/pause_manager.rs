use std::collections::VecDeque;

use glam::{Mat4, Vec2};
use sf_game::{Preferences, Resolution};
use sf_incontrol::{Input, Tick, TwoAxisInputControl};
use sf_maps::draw::{Click, MenuScript, Panel, PauseMenu};
use sf_stage::Frame;

use crate::arrow_handler::ArrowHandler;
use crate::board::Board;
use crate::event_system::{self, EventSystem, Moment, Mouse, Scene, set_selected};
use crate::keybinding_button_handler::{ActivePlayers, KeybindingButtonHandler};
use crate::options_button::OptionsButton;
use crate::real_time::RealTime;
use crate::resolution_setting;
use crate::select_me::{Pad, Selection};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Restart,
    Quit,
    GoToLevelEditor,
    CheckOptions,
    OpenMapSelect,
    CloseMapSelect,
    Select(usize),
    Deselect(usize),
    PointAt(usize),
    Click(usize),
    Toggle { element: usize, on: bool },
}

#[derive(Clone, Copy, Debug)]
struct Panels {
    pause: Panel,
    options: Panel,
    game_settings: Panel,
    keybindings: Panel,
    weapon_selection: Panel,
    map_selection: Panel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rights {
    pub is_network_match: bool,
    pub is_server: bool,
    pub is_allowed_to_change_options: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Presses<'a> {
    pub escape: bool,
    pub left_mouse_button: bool,
    pub is_typing: bool,
    pub devices: &'a [Pad],
    pub mouse: &'a Mouse,
    pub active: ActiveDevice<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct ActiveDevice<'a> {
    pub direction: &'a TwoAxisInputControl,
    pub submit_and_cancel: [bool; 2],
    pub tick: Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Script {
    SelectMe(usize),
    Arrow(usize),
    Keybindings,
    InputModule,
    EventSystem,
}

pub struct PauseManager {
    pub board: Board,
    pub event_system: EventSystem,
    pub is_paused: bool,
    pub is_blurred: bool,
    pub pause_time: f32,
    pub rights: Rights,
    pub is_in_options_menu: bool,
    pub is_in_keybinding_menu: bool,
    pub is_map_selection_active: bool,
    pub used_keyboard: bool,
    pub since_transition: f32,
    pub preferences: Preferences,
    pub options_buttons: Vec<OptionsButton>,
    pub keybindings: KeybindingButtonHandler,
    pub(crate) arrows: Vec<ArrowHandler>,
    pub(crate) selections: Vec<Selection>,
    pub(crate) requests: VecDeque<Request>,
    scripts: Vec<Script>,
    view: (Mat4, [u32; 2]),
    pauses_that_end: Vec<f32>,
    waits_for_nothing: Vec<f32>,
    realtime: RealTime,
    panels: Panels,
    hidden_on_unpause: Option<usize>,
    sounds_to_lower: usize,
}

impl PauseManager {
    pub fn new(board: Board, menu: &PauseMenu, preferences: Preferences) -> Self {
        let PauseMenu { pause, options, game_settings, keybindings, weapon_selection, map_selection, .. } = *menu;
        let arrows: Vec<ArrowHandler> = menu.arrows.iter().map(ArrowHandler::new).collect();
        let handler = KeybindingButtonHandler::new(&menu.keybinding_handler);
        let scripts = menu.update_order.iter().filter_map(|script| match *script {
            MenuScript::SelectMe(element) => Some(Script::SelectMe(element)),
            MenuScript::ArrowHandler(element) => {
                arrows.iter().position(|arrow| arrow.element == element).map(Script::Arrow)
            }
            MenuScript::KeybindingButtonHandler => Some(Script::Keybindings),
            MenuScript::InControlInputModule => Some(Script::InputModule),
            MenuScript::EventSystem => Some(Script::EventSystem),
        });
        let scripts = scripts.collect();
        let mut own = Self {
            board,
            event_system: EventSystem::default(),
            is_paused: false,
            is_blurred: false,
            pause_time: 1.0,
            rights: Rights::default(),
            is_in_options_menu: false,
            is_in_keybinding_menu: false,
            is_map_selection_active: false,
            used_keyboard: false,
            since_transition: 0.0,
            preferences,
            options_buttons: menu.options_buttons.iter().map(OptionsButton::new).collect(),
            keybindings: handler,
            arrows,
            selections: vec![],
            requests: VecDeque::new(),
            scripts,
            view: (Mat4::IDENTITY, [0; 2]),
            pauses_that_end: vec![],
            waits_for_nothing: vec![],
            realtime: RealTime::default(),
            panels: Panels { pause, options, game_settings, keybindings, weapon_selection, map_selection },
            hidden_on_unpause: menu.hidden_on_unpause,
            sounds_to_lower: 0,
        };
        own.keybindings.update_texts(&mut own.board, &own.preferences);
        own
    }

    pub fn set_resolutions(&mut self, resolutions: &[Resolution]) {
        if let Some(button) = self.options_buttons.iter_mut().find(|button| button.is_for("Resolution")) {
            resolution_setting::awake(button, resolutions);
        }
    }

    fn start_the_options(&mut self) {
        for button in &mut self.options_buttons {
            if !button.is_started && self.board.is_seen(button.button) {
                button.start(&mut self.board, &self.preferences);
                self.requests.push_back(Request::CheckOptions);
            }
        }
    }

    pub fn begin_a_frame(&mut self, frame: Frame) {
        self.realtime.pass(frame.unscaled_seconds);
        self.board.begin_a_frame(frame.unscaled_seconds);
    }

    pub fn look_through(&mut self, clip_from_menu: Mat4, size: [u32; 2]) {
        self.view = (clip_from_menu, size);
    }

    pub fn update(&mut self, frame: Frame, presses: Presses, input: &impl Input, players: &mut ActivePlayers) {
        self.start_the_options();
        self.since_transition += frame.unscaled_seconds;
        self.check_keyboard_input(presses);
        self.check_controller_input(presses.devices);
        self.used_keyboard |= presses.left_mouse_button;
        for index in 0..self.scripts.len() {
            match self.scripts[index] {
                Script::SelectMe(element) if self.board.is_seen(element) => {
                    self.update_select_me(element, presses.devices);
                }
                Script::Arrow(index) if self.board.is_seen(self.arrows[index].element) => self.update_the_arrow(index),
                Script::Keybindings if self.board.is_seen(self.keybindings.element) => {
                    self.update_the_keybindings(input, players);
                }
                Script::InputModule => {
                    let ActiveDevice { direction, tick, .. } = presses.active;
                    self.event_system.module.update(direction, tick).expect("the ticks never begin again");
                }
                Script::EventSystem => {
                    let moment = Moment {
                        mouse: presses.mouse,
                        submit_and_cancel: presses.active.submit_and_cancel,
                        realtime_since_startup: self.realtime.since_startup(),
                    };
                    event_system::update(self, moment);
                    if std::mem::take(&mut self.keybindings.wants_a_reset) {
                        self.reset_bindings(players);
                    }
                }
                _ => {}
            }
        }
        self.end_pause();
        self.board.step(Frame { pause_time: self.pause_time, ..frame });
    }

    pub fn end_of_frame(&mut self) {
        self.board.end_of_frame();
        for selection in std::mem::take(&mut self.selections) {
            match selection {
                Selection::SelectMe(element) => set_selected(self, Some(element)),
                Selection::Arrow(index) => self.go_back_from_the_arrow(index),
            }
        }
    }

    pub fn next_request(&mut self) -> Option<Request> {
        self.requests.pop_front()
    }

    pub fn next_request_to_a_page(&mut self) -> Option<Request> {
        let is_to_a_page = |request: &Request| {
            use Request::{Click, CloseMapSelect, Deselect, OpenMapSelect, PointAt, Select, Toggle};
            matches!(
                request,
                OpenMapSelect | CloseMapSelect | Select(_) | Deselect(_) | PointAt(_) | Click(_) | Toggle { .. }
            )
        };
        self.requests.iter().position(is_to_a_page).and_then(|place| self.requests.remove(place))
    }

    fn check_keyboard_input(&mut self, presses: Presses) {
        if presses.is_typing && !self.is_paused || !presses.escape {
            return;
        }
        self.used_keyboard = true;
        if !self.is_away(self.panels.map_selection) {
            self.close_map_select();
        } else if !self.is_away(self.panels.weapon_selection) {
            self.close_weapon_select();
        } else if self.is_in_options_menu || self.is_in_keybinding_menu {
            if self.keybindings.waiting_for_input {
                return self.exit_waiting_state();
            }
            self.back_to_pause();
        } else {
            return if self.is_paused { self.resume() } else { self.pause_the_game() };
        }
        set_selected(self, None);
    }

    fn check_controller_input(&mut self, devices: &[Pad]) {
        for device in devices {
            let goes_back = (device.command_was_pressed || device.action2_was_pressed) && self.is_paused;
            if !goes_back && !device.command_was_pressed {
                continue;
            }
            self.used_keyboard = false;
            if goes_back && !self.is_away(self.panels.map_selection) {
                self.close_map_select();
            } else if goes_back && !self.is_away(self.panels.weapon_selection) {
                self.close_weapon_select();
            } else if goes_back && (self.is_in_options_menu || self.is_in_keybinding_menu) {
                self.back_to_pause();
            } else if self.is_paused {
                self.resume();
            } else {
                self.pause_the_game();
            }
        }
    }

    fn pause_the_game(&mut self) {
        self.pause();
        self.is_blurred = true;
        if !self.rights.is_network_match {
            self.pause_time = 0.0;
        }
    }

    pub fn call_by_name(&mut self, method: &str) {
        self.invoke(&Click { element: None, method: method.to_owned(), flag: false, number: 0 });
    }

    pub fn point_at(&mut self, element: Option<usize>) {
        self.invoke(&Click { element, method: "OnPointerEnter".to_owned(), flag: false, number: 0 });
    }

    fn invoke(&mut self, click: &Click) {
        let Click { element, method, flag, number } = click;
        match (method.as_str(), element) {
            ("SetActive", Some(element)) => self.set_active(*element, *flag),
            ("Resume", _) => self.resume(),
            ("Options", _) => self.options(),
            ("GameSettings", _) => self.game_settings(),
            ("Keybindings", _) => self.keybindings(),
            ("BackToPause", _) => self.back_to_pause(),
            ("OpenMapSelect", _) => self.open_map_select(),
            ("CloseMapSelect", _) => self.close_map_select(),
            ("OpenWeaponScreen", _) => self.open_weapon_screen(*element),
            ("OpenWeaponSelect", _) => self.open_weapon_select(),
            ("CloseWeaponSelect", _) => self.close_weapon_select(),
            ("SetupAction", _) => self.setup_action(*number, false),
            ("SetupActionAlt", _) => self.setup_action(*number, true),
            ("ResetBindings", _) => self.keybindings.wants_a_reset = true,
            ("GoToLevelEditor", _) => self.go_to_level_editor(),
            ("Restart", _) => self.restart(),
            ("Quit", _) => self.quit(),
            ("OnSelect", Some(element)) => self.requests.push_back(Request::Select(*element)),
            ("OnDeselect", Some(element)) => self.requests.push_back(Request::Deselect(*element)),
            ("OnPointerEnter", Some(element)) => self.requests.push_back(Request::PointAt(*element)),
            ("OnClick", Some(element)) => self.requests.push_back(Request::Click(*element)),
            ("OnValueChanged", Some(element)) => {
                self.requests.push_back(Request::Toggle { element: *element, on: *flag });
            }
            _ => {}
        }
    }

    fn is_away(&self, panel: Panel) -> bool {
        self.board.state1(panel.animation)
    }

    fn put_away(&mut self, panel: Panel, is_away: bool) {
        self.board.switch(panel.animation, is_away);
    }

    pub(crate) fn set_active(&mut self, element: usize, is_active: bool) {
        let keys = self.keybindings.keybind_hud;
        let were_the_keys_seen = self.board.is_seen(keys);
        self.board.show(element, is_active);
        if !were_the_keys_seen && self.board.is_seen(keys) {
            self.keybindings.update_texts(&mut self.board, &self.preferences);
        }
        self.stop_the_coroutines_of_what_is_off();
    }

    fn stop_the_coroutines_of_what_is_off(&mut self) {
        let (board, arrows) = (&self.board, &self.arrows);
        self.selections.retain(|selection| match selection {
            Selection::SelectMe(element) => board.is_seen(*element),
            Selection::Arrow(index) => board.is_seen(arrows[*index].element),
        });
    }

    fn fix_shit(&mut self, select_object: usize) {
        if !self.used_keyboard {
            for element in self.board.who_selects_itself_in(select_object) {
                self.select(element);
            }
        }
    }

    fn init_the_options(&mut self, menu: usize) {
        let Rights { is_network_match, is_allowed_to_change_options, .. } = self.rights;
        for button in &mut self.options_buttons {
            if self.board.is_inside(button.button, menu) {
                button.init(&mut self.board, !is_network_match || is_allowed_to_change_options);
            }
        }
    }

    pub fn go_to_level_editor(&mut self) {
        if std::mem::take(&mut self.is_paused) {
            self.requests.push_back(Request::GoToLevelEditor);
        }
    }

    pub fn lower_sound_then(&mut self, begins: bool, mut fade_out_volume: impl FnMut() -> bool) -> usize {
        let waiting = self.sounds_to_lower + usize::from(begins);
        let silent = (0..waiting).filter(|_| fade_out_volume()).count();
        self.sounds_to_lower = waiting - silent;
        silent
    }

    pub fn open_map_select(&mut self) {
        if !self.rights.is_network_match || self.rights.is_server {
            self.fix_shit(self.panels.map_selection.menu);
            self.put_away(self.panels.map_selection, false);
            (self.is_in_options_menu, self.is_in_keybinding_menu) = (false, false);
            self.is_map_selection_active = true;
            self.requests.push_back(Request::OpenMapSelect);
        }
    }

    pub fn close_map_select(&mut self) {
        self.fix_shit(self.panels.options.menu);
        self.put_away(self.panels.map_selection, true);
        self.is_in_options_menu = true;
        self.is_map_selection_active = false;
        self.requests.push_back(Request::CloseMapSelect);
    }

    fn open_weapon_screen(&mut self, options_button: Option<usize>) {
        let is_locked = |own: &OptionsButton| own.locked && Some(own.button) == options_button;
        if !self.options_buttons.iter().any(is_locked) {
            self.open_weapon_select();
        }
    }

    pub fn open_weapon_select(&mut self) {
        self.fix_shit(self.panels.weapon_selection.menu);
        self.put_away(self.panels.weapon_selection, false);
        (self.is_in_options_menu, self.is_in_keybinding_menu) = (false, false);
    }

    pub fn close_weapon_select(&mut self) {
        self.fix_shit(self.panels.options.menu);
        self.put_away(self.panels.weapon_selection, true);
        self.is_in_options_menu = true;
    }

    pub fn resume(&mut self) {
        const SECONDS_UNTIL_THE_PAUSE_ENDS: f32 = 0.3;
        if self.is_paused && !self.is_in_options_menu && !self.is_in_keybinding_menu {
            if let Some(hidden) = self.hidden_on_unpause {
                self.set_active(hidden, false);
            }
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.keybindings, true);
            self.pauses_that_end.push(self.realtime.since_startup() + SECONDS_UNTIL_THE_PAUSE_ENDS);
            self.is_paused = false;
        }
    }

    pub fn pause(&mut self) {
        self.fix_shit(self.panels.pause.menu);
        for button in self.board.buttons_in(self.panels.pause.menu) {
            if self.board.is_seen(button) {
                self.board.deselect(button);
            }
        }
        self.put_away(self.panels.pause, false);
        self.put_away(self.panels.options, true);
        self.put_away(self.panels.keybindings, true);
        self.is_paused = true;
    }

    pub fn options(&mut self) {
        if self.is_paused {
            self.set_active(self.panels.options.menu, true);
            self.fix_shit(self.panels.options.menu);
            self.set_active(self.panels.keybindings.menu, false);
            self.init_the_options(self.panels.options.menu);
            self.is_in_options_menu = true;
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, false);
            self.put_away(self.panels.keybindings, true);
        }
    }

    pub fn game_settings(&mut self) {
        if self.is_paused {
            self.set_active(self.panels.game_settings.menu, true);
            self.fix_shit(self.panels.game_settings.menu);
            self.set_active(self.panels.options.menu, false);
            self.init_the_options(self.panels.game_settings.menu);
            self.is_in_options_menu = true;
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.game_settings, false);
        }
    }

    pub fn keybindings(&mut self) {
        if self.is_paused {
            self.set_active(self.panels.keybindings.menu, true);
            self.fix_shit(self.panels.keybindings.menu);
            self.set_active(self.panels.options.menu, false);
            self.init_the_options(self.panels.keybindings.menu);
            self.is_in_keybinding_menu = true;
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.keybindings, false);
        }
    }

    pub fn back_to_pause(&mut self) {
        if self.is_paused {
            self.fix_shit(self.panels.pause.menu);
            (self.is_in_options_menu, self.is_in_keybinding_menu) = (false, false);
            self.put_away(self.panels.pause, false);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.keybindings, true);
            self.put_away(self.panels.game_settings, true);
        }
    }

    pub fn restart(&mut self) {
        self.requests.extend(self.is_paused.then_some(Request::Restart));
    }

    pub fn quit(&mut self) {
        self.requests.extend(self.is_paused.then_some(Request::Quit));
    }

    pub fn start_pause(&mut self) {
        const SECONDS: f32 = 0.4;
        self.waits_for_nothing.push(self.realtime.since_startup() + SECONDS);
    }

    pub fn to_options(&mut self) {
        const SECONDS: f32 = 0.7;
        self.waits_for_nothing.push(self.realtime.since_startup() + SECONDS);
    }

    pub fn to_pause(&mut self) {
        const SECONDS: f32 = 0.7;
        self.waits_for_nothing.push(self.realtime.since_startup() + SECONDS);
    }

    fn end_pause(&mut self) {
        self.waits_for_nothing.retain(|until| self.realtime.since_startup() < *until);
        let waiting = self.pauses_that_end.len();
        self.pauses_that_end.retain(|until| self.realtime.since_startup() < *until);
        if self.pauses_that_end.len() < waiting && !self.is_paused {
            (self.is_blurred, self.pause_time) = (false, 1.0);
        }
    }
}

impl Scene for PauseManager {
    fn event_system(&mut self) -> &mut EventSystem {
        &mut self.event_system
    }

    fn board(&mut self) -> &mut Board {
        &mut self.board
    }

    fn raycast(&mut self, position: Vec2) -> Option<usize> {
        let (clip_from_menu, size) = self.view;
        self.board.raycast(position, clip_from_menu, size)
    }

    fn call(&mut self, click: &Click) {
        self.invoke(click);
    }
}

#[cfg(test)]
mod tests;
