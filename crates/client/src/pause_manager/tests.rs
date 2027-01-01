use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use glam::Vec2;
use sf_game::{OptionsHolder, Preferences, Resolution};
use sf_incontrol::{Input, InputManager, KeyCode, Platform, Tick, TwoAxisInputControl};
use sf_maps::draw::{
    Arrow, Keybindings, MapPage, MenuScript, OptionButton, Panel, PauseMenu, PreviewCanvas, Screen, SelectionPage,
};
use sf_maps::{AnimationType, CodeAnimation, Curve, StateAnimation, StateCurve, UnityRandom};
use sf_stage::Frame;

use super::{ActiveDevice, PauseManager, Presses, Request, Rights};
use crate::answers::{Answers, compare, list, yes};
use crate::audio_source::AudioSource;
use crate::board::Board;
use crate::dice::Dice;
use crate::event_system::{Mouse, set_selected};
use crate::invented_screen::{button, element, label, picture};
use crate::keybinding_button_handler::ActivePlayers;
use crate::music_handler::MusicHandler;
use crate::select_me::Pad;

const CALLS: [&str; 12] = [
    "Options",
    "GameSettings",
    "Keybindings",
    "BackToPause",
    "Resume",
    "Pause",
    "OpenMapSelect",
    "CloseMapSelect",
    "OpenWeaponSelect",
    "CloseWeaponSelect",
    "Restart",
    "Quit",
];
const TICK: f32 = 1.0 / 64.0;

#[derive(Clone, Copy)]
enum Held {
    Key(KeyCode),
    Mouse(usize),
}

struct Hands(Option<Held>);

impl Input for Hands {
    fn realtime_since_startup(&self) -> f32 {
        0.0
    }

    fn joystick_names(&self) -> Vec<String> {
        vec![]
    }

    fn joystick_button(&self, _: usize, _: usize) -> bool {
        false
    }

    fn joystick_analog(&self, _: usize, _: usize) -> f32 {
        0.0
    }

    fn key(&self, key: KeyCode) -> bool {
        matches!(self.0, Some(Held::Key(held)) if held == key)
    }

    fn mouse_button(&self, button: usize) -> bool {
        matches!(self.0, Some(Held::Mouse(held)) if held == button)
    }

    fn axis_raw(&self, _: &str) -> f32 {
        0.0
    }
}

fn nobodys() -> InputManager {
    InputManager::not_set_up(Platform::new("Nothing", 0))
}

fn players(manager: &mut InputManager) -> ActivePlayers<'_> {
    ActivePlayers { manager, all: vec![] }
}

fn idle(devices: &[Pad]) -> Presses<'_> {
    static UNTOUCHED: OnceLock<(Mouse, TwoAxisInputControl)> = OnceLock::new();
    let (mouse, direction) = UNTOUCHED.get_or_init(Default::default);
    let tick = Tick { number: 0, realtime_since_startup: 0.0, invert_y_axis: false };
    let active = ActiveDevice { direction, submit_and_cancel: [false; 2], tick };
    Presses { escape: false, left_mouse_button: false, is_typing: false, devices, mouse, active }
}

fn still() -> Curve {
    Curve { keys: vec![] }
}

#[derive(Default)]
struct Builder {
    screen: Screen,
    panels: Vec<usize>,
    options_buttons: Vec<OptionButton>,
    arrows: Vec<Arrow>,
    keys: Vec<(usize, String)>,
}

impl Builder {
    fn add(&mut self, parent: Option<usize>, name: &str) -> usize {
        self.screen.elements.push(element(parent, name));
        self.screen.elements.len() - 1
    }

    fn panel(&mut self, parent: usize, name: &str) -> Panel {
        let own = self.add(Some(parent), name);
        let state = StateCurve { curve: still(), duration: 0.3, multiplier: 1.0 };
        self.screen.elements[own].state_animation = Some(StateAnimation {
            animates: AnimationType::Position,
            starts_in_first: true,
            rect_scale: true,
            scale_with_time_scale: false,
            dont_play_for: 0.0,
            axes: [false; 3],
            first: state.clone(),
            second: state,
        });
        self.panels.push(own);
        Panel { menu: own, animation: own }
    }

    fn button(&mut self, parent: usize, name: &str, selects_itself: bool) -> usize {
        let own = self.add(Some(parent), name);
        let element = &mut self.screen.elements[own];
        element.selects_itself = selects_itself;
        element.button = Some(button(own));
        own
    }

    fn text(&mut self, parent: usize, name: &str) -> usize {
        let own = self.add(Some(parent), name);
        self.screen.elements[own].label = Some(label());
        own
    }

    fn rows(&mut self, menu: usize, rows: [&str; 3], dice: &mut Dice) {
        for (index, row) in rows.into_iter().enumerate() {
            let parent = self.add(Some(menu), row);
            let button = self.button(parent, "OptionsButton", index == 0);
            let values = dice.some(1, 5, |_, value| format!("{row}{value}"));
            let text = self.text(button, "Text");
            self.screen.elements[text].position = [1.0, 100.0 * (text + 1) as f32, 0.0];
            if !dice.one_in(3) {
                let lock = self.add(Some(button), dice.of(&["Lock", "lock"]));
                self.screen.elements[lock].picture = Some(picture());
            }
            self.options_buttons.push(OptionButton { row: row.into(), parent, button, text, values });
        }
        let both_arrows = self.add(Some(menu), "Arrows");
        for side in ["Right", "Left"] {
            let element = self.button(both_arrows, side, false);
            self.screen.elements[element].code_animation = Some(CodeAnimation {
                animates: AnimationType::Position,
                looping: false,
                play_on_awake: false,
                disables_object: false,
                in_real_time: false,
                axes: [false; 3],
                curve: still(),
                duration: f32::MAX,
                random_duration: 0.0,
                multiplier: 1.0,
                first_delay: 0.0,
                loops: 0,
                on_end: vec![],
                synced: false,
            });
            self.arrows.push(Arrow { element, both_arrows, right: side == "Right" });
        }
    }

    fn build(mut self, dice: &mut Dice) -> Menu {
        let root = self.add(None, "GameManagement");
        let menu = self.add(Some(root), "Menu");
        let pause = self.panel(menu, "Buttons");
        self.button(pause.menu, "Play", true);
        let hidden_on_unpause = Some(self.button(pause.menu, "EditorConfirmation", false));
        self.button(pause.menu, "Quit", false);
        let options = self.panel(menu, "Options");
        self.rows(options.menu, ["Master", "Fullscreen", "Shake"], dice);
        let game_settings = self.panel(menu, "GameSettings");
        self.rows(game_settings.menu, ["Maps", "weaponSpawns", "HP"], dice);
        let keybindings = self.panel(menu, "Keybindings");
        let keybind_hud = self.add(Some(keybindings.menu), "KeysHud");
        for key in ["Key:Up", "Key:PunchOrFire_Alt"] {
            let text = self.text(keybind_hud, key);
            self.keys.push((text, key.into()));
        }
        self.button(keybind_hud, "UpButton", true);
        let waiting_hud = self.add(Some(keybindings.menu), "WaitingHud");
        let weapon_selection = self.panel(menu, "Weapons");
        self.button(weapon_selection.menu, "Toggle", false);
        let map_selection = self.panel(menu, "Maps");
        self.button(map_selection.menu, "BackButtonMap", true);
        let handler = keybindings.menu;
        let mut scripts: Vec<(usize, MenuScript)> = vec![(handler, MenuScript::KeybindingButtonHandler)];
        let elements = self.screen.elements.iter().enumerate();
        let select_me = elements.filter(|(_, element)| element.selects_itself);
        scripts.extend(select_me.map(|(element, _)| (element, MenuScript::SelectMe(element))));
        scripts.extend(self.arrows.iter().map(|arrow| (arrow.element, MenuScript::ArrowHandler(arrow.element))));
        scripts.sort_by_key(|(element, _)| *element);
        let menu = PauseMenu {
            update_order: scripts.into_iter().map(|(_, script)| script).collect(),
            screen: self.screen,
            options_buttons: self.options_buttons,
            arrows: self.arrows,
            keybinding_handler: Keybindings { handler, keybind_hud, waiting_hud, texts: self.keys },
            pause,
            options,
            game_settings,
            keybindings,
            weapon_selection,
            map_selection,
            weapon_page: SelectionPage::default(),
            map_page: MapPage::default(),
            preview_canvas: PreviewCanvas::default(),
            hidden_on_unpause,
        };
        let board = Board::with(menu.screen.clone(), &[], HashMap::new());
        let own = PauseManager::new(board, &menu, Preferences::new());
        Menu { own, parts: menu, panels: self.panels, pressed: HashSet::new() }
    }
}

struct Menu {
    own: PauseManager,
    parts: PauseMenu,
    panels: Vec<usize>,
    pressed: HashSet<(usize, usize)>,
}

fn preference(own: &PauseManager, name: &str) -> String {
    own.preferences.get(name).map_or("nothing".into(), i32::to_string)
}

fn bits(number: f32) -> String {
    format!("{:08x}", number.to_bits())
}

impl Menu {
    fn tell(&self, answers: &mut Answers) {
        let Self { own, parts, .. } = self;
        let board = &own.board;
        let flags = [own.is_paused, own.is_in_options_menu, own.is_in_keybinding_menu, own.used_keyboard].map(yes);
        let times = [own.since_transition, own.pause_time].map(bits);
        let last = [own.is_map_selection_active, own.keybindings.waiting_for_input].map(yes);
        answers.say(format_args!("{} {} {}", flags.join(" "), times.join(" "), last.join(" ")));
        answers.say(list(self.panels.iter().map(|panel| yes(board.state1(*panel)))));
        answers.say(list((0..parts.screen.elements.len()).map(|element| yes(board.is_on(element)))));
        let selected = own.event_system.current_selected().map_or("-1".into(), |element| element.to_string());
        answers.say(format_args!("selected {selected}"));
        let text = |element: usize| board.label(element).map_or("", |label| &label.text);
        for option in &own.options_buttons {
            let known = parts.options_buttons.iter().find(|known| known.button == option.button).expect("an option");
            let kept = preference(own, &known.row);
            answers.say(format_args!("{} {} {kept}", yes(option.locked), text(known.text)));
        }
        for arrows in parts.arrows.chunks(2) {
            let height = bits(board.world_position(arrows[0].both_arrows).y);
            answers.say(format_args!(
                "{height} {}",
                list(arrows.iter().map(|arrow| yes(board.is_playing(arrow.element))))
            ));
        }
        for (element, key) in &parts.keybinding_handler.texts {
            let size = board.label(*element).map_or(0.0, |label| label.size);
            answers.say(format_args!("{} {} {}", text(*element), bits(size), preference(own, key)));
        }
    }

    fn step(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let seconds = dice.of(&[1.0, 2.0]) / 64.0;
        let unscaled_seconds = dice.of(&[1.0, 2.0, 20.0, 40.0]) / 64.0;
        let (escape, left_mouse_button, is_typing) = (dice.one_in(6), dice.one_in(12), dice.one_in(10));
        let keys = [
            Held::Key(KeyCode::W),
            Held::Key(KeyCode::LeftShift),
            Held::Key(KeyCode::Return),
            Held::Mouse(0),
            Held::Mouse(1),
            Held::Mouse(3),
        ];
        let hands = Hands(dice.one_in(4).then(|| dice.of(&keys)));
        let frame = Frame { seconds, unscaled_seconds, pause_time: self.own.pause_time };
        self.own.begin_a_frame(frame);
        let devices = [0, 1].map(|pad| self.press(pad, dice));
        self.act(dice, answers);
        let presses = Presses { escape, left_mouse_button, is_typing, ..idle(&devices) };
        let mut manager = nobodys();
        self.own.update(frame, presses, &hands, &mut players(&mut manager));
        self.own.end_of_frame();
        self.answer_the_requests(answers);
        self.tell(answers);
    }

    fn press(&mut self, pad: usize, dice: &mut Dice) -> Pad {
        let is_down = [0, 1, 2].map(|_| dice.one_in(9));
        let was_pressed = [0, 1, 2].map(|button| {
            let was_down = !self.pressed.insert((pad, button));
            if !is_down[button] {
                self.pressed.remove(&(pad, button));
            }
            is_down[button] && !was_down
        });
        let tilt = dice.of(&[0.0, 0.0, 0.0, 0.05, 0.4]);
        Pad {
            command_was_pressed: was_pressed[0],
            action2_was_pressed: was_pressed[2],
            any_button: is_down.contains(&true),
            left_stick: Vec2::new(tilt, 0.0),
            right_stick: Vec2::ZERO,
        }
    }

    fn act(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let own = &mut self.own;
        match dice.roll(5) {
            0 => {
                let there: Vec<usize> =
                    own.board.buttons_in(0).into_iter().filter(|button| own.board.is_seen(*button)).collect();
                if !there.is_empty() {
                    set_selected(own, Some(dice.of(&there)));
                }
            }
            1 => {
                let call = dice.of(&CALLS);
                match call {
                    "Options" => own.options(),
                    "GameSettings" => own.game_settings(),
                    "Keybindings" => own.keybindings(),
                    "BackToPause" => own.back_to_pause(),
                    "Resume" => own.resume(),
                    "Pause" => own.pause(),
                    "OpenMapSelect" => own.open_map_select(),
                    "CloseMapSelect" => own.close_map_select(),
                    "OpenWeaponSelect" => own.open_weapon_select(),
                    "CloseWeaponSelect" => own.close_weapon_select(),
                    "Restart" => own.restart(),
                    _ => own.quit(),
                }
                self.answer_the_requests(answers);
                answers.ask(call, Some("nothing".into()));
            }
            2 if own.board.is_seen(self.parts.keybinding_handler.handler) => {
                let action = dice.roll(9) as i32;
                own.setup_action(action, dice.chance());
            }
            3 if dice.one_in(6) => {
                own.reset_bindings(&mut players(&mut nobodys()));
                answers.ask("ResetBindings", Some("nothing".into()));
            }
            4 if dice.one_in(3) => {
                let button = dice.of(&own.options_buttons).button;
                own.open_weapon_screen(Some(button));
                answers.ask("OpenWeaponScreen", Some("nothing".into()));
            }
            _ => {}
        }
    }

    fn answer_the_requests(&mut self, answers: &mut Answers) {
        const RESOLUTION: Resolution = Resolution { width: 800, height: 600, refresh_rate: 60 };
        while let Some(request) = self.own.next_request() {
            match request {
                Request::Restart => answers.say("restarts"),
                Request::Quit => answers.say("quits"),
                Request::CheckOptions => {
                    let preferences = &mut self.own.preferences;
                    let _ = OptionsHolder::default().check_options(preferences, &[RESOLUTION], &mut None);
                }
                _ => {}
            }
        }
    }
}

#[test]
fn the_menu_does_what_it_does_in_the_game() {
    compare("PauseManager", |dice, answers| {
        dice.roll(1_000_000);
        let (is_network_match, is_server, is_public) = (dice.one_in(3), dice.chance(), dice.chance());
        let mut menu = Builder::default().build(dice);
        menu.own.rights = Rights { is_network_match, is_server, is_allowed_to_change_options: is_server && !is_public };
        menu.own.start_the_options();
        menu.answer_the_requests(answers);
        menu.tell(answers);
        for _ in 0..40 {
            menu.step(dice, answers);
        }
    });
}

#[test]
fn a_pause_ends_a_moment_after_the_menu_is_closed() {
    let mut menu = Builder::default().build(&mut Dice::begin("a pause"));
    let own = &mut menu.own;
    let escape = Presses { escape: true, ..idle(&[]) };
    let (frame, hands, mut manager) = (Frame::of(TICK), Hands(None), nobodys());
    own.update(frame, escape, &hands, &mut players(&mut manager));
    assert!(own.is_paused && own.is_blurred && own.pause_time == 0.0);
    own.update(frame, escape, &hands, &mut players(&mut manager));
    assert!(!own.is_paused && own.is_blurred && own.pause_time == 0.0);
    let frame = Frame { unscaled_seconds: 0.3, ..frame };
    own.begin_a_frame(frame);
    own.update(frame, Presses { escape: false, ..escape }, &hands, &mut players(&mut manager));
    assert!(!own.is_blurred && own.pause_time > 0.0);
}

#[test]
fn some_coroutines_of_the_menu_only_wait() {
    compare("PauseManager.Waits", |dice, answers| {
        dice.roll(1_000_000);
        let mut own = Builder::default().build(&mut Dice::begin("a menu")).own;
        for _ in 0..40 {
            own.begin_a_frame(Frame { unscaled_seconds: dice.of(&[1.0, 3.0, 9.0]) / 64.0, ..Frame::of(0.0) });
            if dice.one_in(6) {
                dice.of(&[PauseManager::start_pause, PauseManager::to_options, PauseManager::to_pause])(&mut own);
            }
            own.end_pause();
            answers.say(own.waits_for_nothing.len());
        }
    });
}

#[test]
fn the_music_fades_before_the_level_editor_opens_as_in_the_game() {
    let mut own = Builder::default().build(&mut Dice::begin("a way to the editor")).own;
    compare("PauseManager.GoToLevelEditor", |dice, answers| {
        let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
        let sources = [(); 3].map(|()| AudioSource::new(None, [dice.roll(17) as f32 / 16.0, 1.0, 0.0]));
        let [special_au, special_au2, au] = sources;
        let mut music = MusicHandler::awake(vec![], [au, special_au, special_au2], 0.0, &mut random);
        own.rights.is_network_match = dice.chance();
        own.is_paused = !dice.one_in(4);
        own.sounds_to_lower = 0;
        for frame in 0..15 {
            let seconds = dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.03]);
            let mut begins = false;
            if frame == 1 || dice.one_in(9) {
                own.go_to_level_editor();
                begins = std::iter::from_fn(|| own.next_request()).any(|own| own == Request::GoToLevelEditor);
                if begins && own.rights.is_network_match {
                    answers.say("disconnects no");
                }
                own.is_paused = dice.chance();
            }
            for _ in 0..own.lower_sound_then(begins, || music.fade_out_volume(seconds)) {
                answers.say("loads LevelEditor");
            }
            let volumes = [&music.special_au, &music.special_au2, &music.au];
            let volumes = volumes.map(|source| format!("{:08x}", source.volume().to_bits())).join(",");
            answers.say(format_args!("{} {volumes} {}", yes(own.is_paused), own.sounds_to_lower));
        }
    });
}
