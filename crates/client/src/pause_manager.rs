use sf_maps::draw::{Click, Panel, PauseMenu};
use sf_stage::Frame;

use crate::board::Board;
use crate::event_system::{EventSystem, MoveDirection};

const SECONDS_UNTIL_THE_PAUSE_ENDS: f32 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presses {
    pub command: bool,
    pub action1: bool,
    pub action2: bool,
    pub direction: Option<MoveDirection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Restart,
    Quit,
    ChangeOption(usize),
    Select(usize),
    Deselect(usize),
    ToggleWeapon { element: usize, on: bool },
    ToggleWeaponCategory { element: usize, on: bool },
    Many(Vec<Request>),
}

fn combine_requests(first: Option<Request>, second: Option<Request>) -> Option<Request> {
    match (first, second) {
        (Some(first), Some(second)) => Some(Request::Many(vec![first, second])),
        (first, second) => first.or(second),
    }
}

struct Panels {
    pause: Panel,
    options: Panel,
    game_settings: Panel,
    keybindings: Panel,
    weapon_selection: Panel,
    map_selection: Panel,
}

pub struct PauseManager {
    pub board: Board,
    pub event_system: EventSystem,
    pub is_paused: bool,
    pub is_blurred: bool,
    pub pause_time: f32,
    pub is_network_match: bool,
    is_in_options_menu: bool,
    is_in_keybinding_menu: bool,
    used_keyboard: bool,
    pauses_that_end: Vec<f32>,
    panels: Panels,
    hidden_on_unpause: Option<usize>,
}

impl PauseManager {
    pub fn new(board: Board, menu: &PauseMenu) -> Self {
        let PauseMenu { pause, options, game_settings, keybindings, weapon_selection, map_selection, .. } = *menu;
        Self {
            board,
            event_system: EventSystem::default(),
            is_paused: false,
            is_blurred: false,
            pause_time: 1.0,
            is_network_match: false,
            is_in_options_menu: false,
            is_in_keybinding_menu: false,
            used_keyboard: false,
            pauses_that_end: Vec::new(),
            hidden_on_unpause: menu.hidden_on_unpause,
            panels: Panels { pause, options, game_settings, keybindings, weapon_selection, map_selection },
        }
    }

    pub fn update(&mut self, frame: Frame) {
        self.end_pause(frame.unscaled_seconds);
        self.board.step(frame, self.pause_time == 0.0);
    }

    pub fn check_keyboard_input(&mut self) -> Option<Request> {
        self.used_keyboard = true;
        if !self.is_away(self.panels.map_selection) {
            self.close_map_select();
        } else if !self.is_away(self.panels.weapon_selection) {
            self.close_weapon_select();
        } else if self.is_in_options_menu || self.is_in_keybinding_menu {
            self.back_to_pause();
        } else if self.is_paused {
            self.resume();
            return self.take_ui_events();
        } else {
            self.pause_the_game();
            return self.take_ui_events();
        }
        self.event_system.set_selected(&mut self.board, None);
        self.take_ui_events()
    }

    pub fn check_controller_input(&mut self, presses: Presses) -> Option<Request> {
        if presses.command || presses.action2 && self.is_paused {
            self.used_keyboard = false;
            if self.is_paused && !self.is_away(self.panels.map_selection) {
                self.close_map_select();
            } else if self.is_paused && !self.is_away(self.panels.weapon_selection) {
                self.close_weapon_select();
            } else if self.is_paused && (self.is_in_options_menu || self.is_in_keybinding_menu) {
                self.back_to_pause();
            } else if self.is_paused {
                self.resume();
            } else {
                self.pause_the_game();
            }
            return None;
        }
        if let Some(direction) = presses.direction.filter(|_| self.is_paused) {
            self.event_system.move_selection(&mut self.board, direction);
            if let Some(request) = self.take_ui_events() {
                return Some(request);
            }
        }
        let submitted = self.event_system.current_selected().filter(|_| presses.action1 && self.is_paused);
        submitted.and_then(|element| self.click(element))
    }

    fn pause_the_game(&mut self) {
        self.pause();
        self.is_blurred = true;
        if !self.is_network_match {
            self.pause_time = 0.0;
        }
    }

    pub fn click(&mut self, element: usize) -> Option<Request> {
        let event_request = self.take_ui_events();
        let Some(button) = self.board.button(element) else { return event_request };
        let calls = button.on_click.clone();
        let click_request = if calls.is_empty() {
            self.is_in_options_menu.then_some(Request::ChangeOption(element))
        } else {
            calls.into_iter().filter_map(|call| self.invoke(&call)).last()
        };
        combine_requests(event_request, click_request).or_else(|| self.take_ui_events())
    }

    fn take_ui_events(&mut self) -> Option<Request> {
        let mut requests: Vec<Request> =
            self.event_system.take_events().into_iter().filter_map(|event| self.invoke(&event)).collect();
        match requests.len() {
            0 => None,
            1 => requests.pop(),
            _ => Some(Request::Many(requests)),
        }
    }

    fn invoke(&mut self, Click { element, method, flag }: &Click) -> Option<Request> {
        match (method.as_str(), element) {
            ("SetActive", Some(element)) => self.board.show(*element, *flag),
            ("Resume", _) => self.resume(),
            ("Options", _) => self.options(),
            ("GameSettings", _) => self.game_settings(),
            ("Keybindings", _) => self.keybindings(),
            ("BackToPause", _) => self.back_to_pause(),
            ("OpenMapSelect", _) => self.open_map_select(),
            ("CloseMapSelect", _) => self.close_map_select(),
            ("OpenWeaponScreen", _) => self.open_weapon_select(),
            ("CloseWeaponSelect", _) => self.close_weapon_select(),
            ("Restart", _) => return self.is_paused.then_some(Request::Restart),
            ("Quit", _) => return self.is_paused.then_some(Request::Quit),
            ("OnSelect", Some(element)) if self.board.is_inside(*element, self.panels.weapon_selection.menu) => {
                return Some(Request::Select(*element));
            }
            ("OnDeselect", Some(element)) if self.board.is_inside(*element, self.panels.weapon_selection.menu) => {
                return Some(Request::Deselect(*element));
            }
            ("OnSingleWeaponToggle", Some(element))
                if self.board.is_inside(*element, self.panels.weapon_selection.menu) =>
            {
                return Some(Request::ToggleWeapon { element: *element, on: *flag });
            }
            ("OnWeaponCategoryToggle", Some(element))
                if self.board.is_inside(*element, self.panels.weapon_selection.menu) =>
            {
                return Some(Request::ToggleWeaponCategory { element: *element, on: *flag });
            }
            _ => {}
        }
        None
    }

    fn is_away(&self, panel: Panel) -> bool {
        self.board.state1(panel.animation)
    }

    fn put_away(&mut self, panel: Panel, is_away: bool) {
        self.board.switch(panel.animation, is_away);
    }

    fn select_first(&mut self, panel: Panel) {
        if !self.used_keyboard {
            let first = self.board.selected_by_itself(panel.menu);
            self.event_system.set_selected(&mut self.board, first);
        }
    }

    fn open_map_select(&mut self) {
        if !self.is_network_match {
            self.select_first(self.panels.map_selection);
            self.put_away(self.panels.map_selection, false);
            (self.is_in_options_menu, self.is_in_keybinding_menu) = (false, false);
        }
    }

    fn close_map_select(&mut self) {
        self.select_first(self.panels.options);
        self.put_away(self.panels.map_selection, true);
        self.is_in_options_menu = true;
    }

    fn open_weapon_select(&mut self) {
        self.select_first(self.panels.weapon_selection);
        self.put_away(self.panels.weapon_selection, false);
        (self.is_in_options_menu, self.is_in_keybinding_menu) = (false, false);
    }

    fn close_weapon_select(&mut self) {
        self.select_first(self.panels.options);
        self.put_away(self.panels.weapon_selection, true);
        self.is_in_options_menu = true;
    }

    fn resume(&mut self) {
        if self.is_paused && !self.is_in_options_menu && !self.is_in_keybinding_menu {
            if let Some(hidden) = self.hidden_on_unpause {
                self.board.show(hidden, false);
            }
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.keybindings, true);
            self.pauses_that_end.push(SECONDS_UNTIL_THE_PAUSE_ENDS);
            self.is_paused = false;
        }
    }

    fn pause(&mut self) {
        self.select_first(self.panels.pause);
        let buttons = self.board.buttons_in(self.panels.pause.menu);
        self.event_system.deselect(&mut self.board, &buttons);
        self.put_away(self.panels.pause, false);
        self.put_away(self.panels.options, true);
        self.put_away(self.panels.keybindings, true);
        self.is_paused = true;
    }

    fn options(&mut self) {
        if self.is_paused {
            self.board.show(self.panels.options.menu, true);
            self.select_first(self.panels.options);
            self.board.show(self.panels.keybindings.menu, false);
            self.is_in_options_menu = true;
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, false);
            self.put_away(self.panels.keybindings, true);
        }
    }

    fn game_settings(&mut self) {
        if self.is_paused {
            self.board.show(self.panels.game_settings.menu, true);
            self.select_first(self.panels.game_settings);
            self.board.show(self.panels.options.menu, false);
            self.is_in_options_menu = true;
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.game_settings, false);
        }
    }

    fn keybindings(&mut self) {
        if self.is_paused {
            self.board.show(self.panels.keybindings.menu, true);
            self.select_first(self.panels.keybindings);
            self.board.show(self.panels.options.menu, false);
            self.is_in_keybinding_menu = true;
            self.put_away(self.panels.pause, true);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.keybindings, false);
        }
    }

    fn back_to_pause(&mut self) {
        if self.is_paused {
            self.select_first(self.panels.pause);
            (self.is_in_options_menu, self.is_in_keybinding_menu) = (false, false);
            self.put_away(self.panels.pause, false);
            self.put_away(self.panels.options, true);
            self.put_away(self.panels.keybindings, true);
            self.put_away(self.panels.game_settings, true);
        }
    }

    fn end_pause(&mut self, unscaled_seconds: f32) {
        self.pauses_that_end.iter_mut().for_each(|left| *left -= unscaled_seconds);
        let is_one_over = self.pauses_that_end.iter().any(|left| *left <= 0.0);
        self.pauses_that_end.retain(|left| *left > 0.0);
        if is_one_over && !self.is_paused {
            (self.is_blurred, self.pause_time) = (false, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Button, Click, Element, Neighbours, Panel, PauseMenu, Screen};
    use sf_maps::{Animated, Curve, StateAnimation, StateCurve};
    use sf_stage::Frame;

    use super::{PauseManager, Presses, Request, combine_requests};
    use crate::board::Board;

    const LONG: Frame = Frame { seconds: 0.0, unscaled_seconds: 1.0 };

    fn panel(name: &str) -> Element {
        let state = StateCurve { curve: Curve { keys: vec![] }, duration: 0.3, multiplier: 1.0 };
        Element {
            name: name.into(),
            parent: Some(0),
            is_active: true,
            frame: None,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            label: None,
            picture: None,
            code_animation: None,
            state_animation: Some(StateAnimation {
                animates: Animated::Position,
                starts_in_first: true,
                rect_scale: true,
                scale_with_time_scale: false,
                dont_play_for: 0.0,
                axes: [false; 3],
                first: state.clone(),
                second: state,
            }),
            is_mask: false,
            stays_at_origin: false,
            selects_itself: false,
            button: None,
            colors_by_id: None,
        }
    }

    fn menu() -> PauseManager {
        let names = ["pause", "options", "game settings", "keybindings", "weapons", "maps"];
        let mut elements = vec![Element { parent: None, state_animation: None, ..panel("menu") }];
        elements.extend(names.map(panel));
        elements[5].button = Some(Button {
            normal: [1.0; 4],
            highlighted: [0.5; 4],
            pressed: [0.25; 4],
            graphic: 5,
            neighbours: Neighbours::default(),
            on_click: Vec::new(),
            on_select: Vec::new(),
            on_deselect: vec![Click { element: None, method: "OnDeselect".into(), flag: false }],
        });
        let own = |menu: usize| Panel { menu, animation: menu };
        let menu = PauseMenu {
            screen: Screen { elements },
            pause: own(1),
            options: own(2),
            game_settings: own(3),
            keybindings: own(4),
            weapon_selection: own(5),
            map_selection: own(6),
            hidden_on_unpause: None,
        };
        PauseManager::new(Board::with(menu.screen.clone(), &[], HashMap::new()), &menu)
    }

    fn call(menu: &mut PauseManager, method: &str) -> Option<Request> {
        menu.invoke(&Click { element: None, method: method.into(), flag: false })
    }

    #[test]
    fn escape_opens_and_closes_the_menu_and_goes_back_in_it() {
        let mut menu = menu();
        let _ = menu.check_keyboard_input();
        assert!(menu.is_paused && menu.is_blurred && !menu.is_away(menu.panels.pause));
        assert_eq!(menu.pause_time, 0.0);
        call(&mut menu, "GameSettings");
        call(&mut menu, "OpenMapSelect");
        assert!(!menu.is_away(menu.panels.map_selection));
        let _ = menu.check_keyboard_input();
        assert!(menu.is_away(menu.panels.map_selection) && menu.is_paused);
        let _ = menu.check_keyboard_input();
        assert!(!menu.is_away(menu.panels.pause) && menu.is_paused);
        let _ = menu.check_keyboard_input();
        assert!(!menu.is_paused && menu.pause_time == 0.0);
        menu.update(LONG);
        assert!(!menu.is_blurred && menu.pause_time > 0.0);
    }

    #[test]
    fn time_goes_on_online_and_only_the_menu_quits() {
        let mut menu = menu();
        assert_eq!(call(&mut menu, "Quit"), None);
        menu.is_network_match = true;
        assert_eq!(menu.check_controller_input(Presses { command: true, ..Presses::default() }), None);
        assert!(menu.is_paused && menu.pause_time > 0.0);
        assert_eq!(call(&mut menu, "Quit"), Some(Request::Quit));
        assert_eq!(call(&mut menu, "Restart"), Some(Request::Restart));
    }

    #[test]
    fn escape_delivers_the_weapon_deselect_request() {
        let mut menu = menu();
        menu.is_paused = true;
        menu.board.switch(menu.panels.weapon_selection.animation, false);
        let selected = menu.panels.weapon_selection.menu;
        menu.event_system.set_selected(&mut menu.board, Some(selected));
        assert_eq!(menu.check_keyboard_input(), Some(Request::Deselect(selected)));
    }

    #[test]
    fn simultaneous_ui_requests_keep_their_order() {
        let requests = combine_requests(Some(Request::Select(2)), Some(Request::Deselect(3)));
        assert_eq!(requests, Some(Request::Many(vec![Request::Select(2), Request::Deselect(3)])));
    }
}
