use std::collections::HashSet;
use std::sync::Arc;

use glam::Vec2;
use sf_incontrol::{Input, KeyCode};
use sf_xinputdotnetpure::{Imports, PluggedIn, RawState};
use winit::event::MouseButton;
use winit::keyboard::KeyCode as Pressed;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Board(Pressed),
    Mouse(MouseButton),
}

const AXIS_PER_PIXEL: f32 = 0.5;

pub fn key_named(name: &str) -> Option<Key> {
    match name {
        "Mouse0" => Some(Key::Mouse(MouseButton::Left)),
        "Mouse1" => Some(Key::Mouse(MouseButton::Right)),
        "Mouse2" => Some(Key::Mouse(MouseButton::Middle)),
        _ => KEYS.iter().find(|(_, own)| format!("{own:?}") == name).map(|(key, _)| Key::Board(*key)),
    }
}

#[derive(Debug, Default)]
pub struct UnityInput {
    keys: HashSet<KeyCode>,
    went_down: HashSet<KeyCode>,
    mouse_buttons: HashSet<usize>,
    any_key_went_down: bool,
    pads: Arc<PluggedIn>,
    mouse_moves: Vec2,
    mouse_moved: Vec2,
    realtime_since_startup: f32,
}

impl UnityInput {
    pub fn begin_a_frame(&mut self, seconds: f32) {
        self.realtime_since_startup += seconds;
        self.mouse_moved = std::mem::take(&mut self.mouse_moves);
    }

    pub fn plug_in(&self, pads: [Option<RawState>; 4]) {
        for (pad, state) in pads.into_iter().enumerate() {
            self.pads.set(pad, state);
        }
    }

    pub fn move_the_mouse(&mut self, pixels: Vec2) {
        self.mouse_moves += Vec2::new(pixels.x, -pixels.y);
    }

    pub fn mouse_axes(&self) -> [f32; 2] {
        const SENSITIVITY: f32 = 0.1;
        (self.mouse_moved * (AXIS_PER_PIXEL * SENSITIVITY)).to_array()
    }

    pub fn change(&mut self, key: Key, is_down: bool) {
        self.any_key_went_down |= is_down && !self.is_held(key);
        match key {
            Key::Board(key) => {
                if let Some(key) = key_code(key) {
                    if is_down && !self.keys.contains(&key) {
                        self.went_down.insert(key);
                    }
                    change(&mut self.keys, key, is_down);
                }
            }
            Key::Mouse(button) => change(&mut self.mouse_buttons, number_of(button), is_down),
        }
    }

    fn is_held(&self, key: Key) -> bool {
        match key {
            Key::Board(key) => key_code(key).is_some_and(|key| self.keys.contains(&key)),
            Key::Mouse(button) => self.mouse_buttons.contains(&number_of(button)),
        }
    }

    pub fn any_key(&self) -> bool {
        !self.keys.is_empty() || !self.mouse_buttons.is_empty()
    }

    pub fn any_key_down(&self) -> bool {
        self.any_key_went_down
    }

    pub fn key_down(&self, key: KeyCode) -> bool {
        self.went_down.contains(&key)
    }

    pub fn end_of_frame(&mut self) {
        self.went_down.clear();
        self.any_key_went_down = false;
    }

    pub fn let_go(&mut self) {
        self.keys.clear();
        self.mouse_buttons.clear();
    }
}

fn change<T: Eq + std::hash::Hash>(held: &mut HashSet<T>, key: T, is_down: bool) {
    if is_down {
        held.insert(key);
    } else {
        held.remove(&key);
    }
}

impl Input for UnityInput {
    fn realtime_since_startup(&self) -> f32 {
        self.realtime_since_startup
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
        self.keys.contains(&key)
    }

    fn key_went_down(&self, key: KeyCode) -> bool {
        self.key_down(key)
    }

    fn mouse_button(&self, button: usize) -> bool {
        self.mouse_buttons.contains(&button)
    }

    fn axis_raw(&self, name: &str) -> f32 {
        match name {
            "mouse x" => self.mouse_moved.x * AXIS_PER_PIXEL,
            "mouse y" => self.mouse_moved.y * AXIS_PER_PIXEL,
            _ => 0.0,
        }
    }

    fn fixed_delta_time(&self) -> f32 {
        0.01666
    }

    fn x_input(&self) -> Option<Arc<dyn Imports>> {
        Some(Arc::clone(&self.pads) as Arc<dyn Imports>)
    }
}

fn number_of(button: MouseButton) -> usize {
    match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::Back => 3,
        MouseButton::Forward => 4,
        MouseButton::Other(number) => usize::from(number),
    }
}

pub fn key_code(key: Pressed) -> Option<KeyCode> {
    KEYS.iter().find(|(own, _)| *own == key).map(|(_, code)| *code)
}

const KEYS: [(Pressed, KeyCode); 105] = [
    (Pressed::Backspace, KeyCode::Backspace),
    (Pressed::Tab, KeyCode::Tab),
    (Pressed::Enter, KeyCode::Return),
    (Pressed::Escape, KeyCode::Escape),
    (Pressed::Space, KeyCode::Space),
    (Pressed::Quote, KeyCode::Quote),
    (Pressed::Comma, KeyCode::Comma),
    (Pressed::Minus, KeyCode::Minus),
    (Pressed::Period, KeyCode::Period),
    (Pressed::Slash, KeyCode::Slash),
    (Pressed::Digit0, KeyCode::Alpha0),
    (Pressed::Digit1, KeyCode::Alpha1),
    (Pressed::Digit2, KeyCode::Alpha2),
    (Pressed::Digit3, KeyCode::Alpha3),
    (Pressed::Digit4, KeyCode::Alpha4),
    (Pressed::Digit5, KeyCode::Alpha5),
    (Pressed::Digit6, KeyCode::Alpha6),
    (Pressed::Digit7, KeyCode::Alpha7),
    (Pressed::Digit8, KeyCode::Alpha8),
    (Pressed::Digit9, KeyCode::Alpha9),
    (Pressed::Semicolon, KeyCode::Semicolon),
    (Pressed::Equal, KeyCode::Equals),
    (Pressed::BracketLeft, KeyCode::LeftBracket),
    (Pressed::Backslash, KeyCode::Backslash),
    (Pressed::BracketRight, KeyCode::RightBracket),
    (Pressed::Backquote, KeyCode::BackQuote),
    (Pressed::KeyA, KeyCode::A),
    (Pressed::KeyB, KeyCode::B),
    (Pressed::KeyC, KeyCode::C),
    (Pressed::KeyD, KeyCode::D),
    (Pressed::KeyE, KeyCode::E),
    (Pressed::KeyF, KeyCode::F),
    (Pressed::KeyG, KeyCode::G),
    (Pressed::KeyH, KeyCode::H),
    (Pressed::KeyI, KeyCode::I),
    (Pressed::KeyJ, KeyCode::J),
    (Pressed::KeyK, KeyCode::K),
    (Pressed::KeyL, KeyCode::L),
    (Pressed::KeyM, KeyCode::M),
    (Pressed::KeyN, KeyCode::N),
    (Pressed::KeyO, KeyCode::O),
    (Pressed::KeyP, KeyCode::P),
    (Pressed::KeyQ, KeyCode::Q),
    (Pressed::KeyR, KeyCode::R),
    (Pressed::KeyS, KeyCode::S),
    (Pressed::KeyT, KeyCode::T),
    (Pressed::KeyU, KeyCode::U),
    (Pressed::KeyV, KeyCode::V),
    (Pressed::KeyW, KeyCode::W),
    (Pressed::KeyX, KeyCode::X),
    (Pressed::KeyY, KeyCode::Y),
    (Pressed::KeyZ, KeyCode::Z),
    (Pressed::Delete, KeyCode::Delete),
    (Pressed::Numpad0, KeyCode::Keypad0),
    (Pressed::Numpad1, KeyCode::Keypad1),
    (Pressed::Numpad2, KeyCode::Keypad2),
    (Pressed::Numpad3, KeyCode::Keypad3),
    (Pressed::Numpad4, KeyCode::Keypad4),
    (Pressed::Numpad5, KeyCode::Keypad5),
    (Pressed::Numpad6, KeyCode::Keypad6),
    (Pressed::Numpad7, KeyCode::Keypad7),
    (Pressed::Numpad8, KeyCode::Keypad8),
    (Pressed::Numpad9, KeyCode::Keypad9),
    (Pressed::NumpadDecimal, KeyCode::KeypadPeriod),
    (Pressed::NumpadDivide, KeyCode::KeypadDivide),
    (Pressed::NumpadMultiply, KeyCode::KeypadMultiply),
    (Pressed::NumpadSubtract, KeyCode::KeypadMinus),
    (Pressed::NumpadAdd, KeyCode::KeypadPlus),
    (Pressed::NumpadEnter, KeyCode::KeypadEnter),
    (Pressed::NumpadEqual, KeyCode::KeypadEquals),
    (Pressed::ArrowUp, KeyCode::UpArrow),
    (Pressed::ArrowDown, KeyCode::DownArrow),
    (Pressed::ArrowRight, KeyCode::RightArrow),
    (Pressed::ArrowLeft, KeyCode::LeftArrow),
    (Pressed::Insert, KeyCode::Insert),
    (Pressed::Home, KeyCode::Home),
    (Pressed::End, KeyCode::End),
    (Pressed::PageUp, KeyCode::PageUp),
    (Pressed::PageDown, KeyCode::PageDown),
    (Pressed::F1, KeyCode::F1),
    (Pressed::F2, KeyCode::F2),
    (Pressed::F3, KeyCode::F3),
    (Pressed::F4, KeyCode::F4),
    (Pressed::F5, KeyCode::F5),
    (Pressed::F6, KeyCode::F6),
    (Pressed::F7, KeyCode::F7),
    (Pressed::F8, KeyCode::F8),
    (Pressed::F9, KeyCode::F9),
    (Pressed::F10, KeyCode::F10),
    (Pressed::F11, KeyCode::F11),
    (Pressed::F12, KeyCode::F12),
    (Pressed::F13, KeyCode::F13),
    (Pressed::F14, KeyCode::F14),
    (Pressed::F15, KeyCode::F15),
    (Pressed::NumLock, KeyCode::Numlock),
    (Pressed::CapsLock, KeyCode::CapsLock),
    (Pressed::ShiftRight, KeyCode::RightShift),
    (Pressed::ShiftLeft, KeyCode::LeftShift),
    (Pressed::ControlRight, KeyCode::RightControl),
    (Pressed::ControlLeft, KeyCode::LeftControl),
    (Pressed::AltRight, KeyCode::RightAlt),
    (Pressed::AltLeft, KeyCode::LeftAlt),
    (Pressed::SuperRight, KeyCode::RightCommand),
    (Pressed::SuperLeft, KeyCode::LeftCommand),
    (Pressed::ContextMenu, KeyCode::Menu),
];

#[cfg(test)]
mod tests {
    use sf_incontrol::{Input, KeyCode};
    use winit::event::MouseButton;
    use winit::keyboard::KeyCode as Pressed;

    use super::Key;
    use super::UnityInput;

    #[test]
    fn a_key_is_held_until_it_is_let_go() {
        let mut held = UnityInput::default();
        held.change(Key::Board(Pressed::ShiftRight), true);
        held.change(Key::Mouse(MouseButton::Right), true);
        assert!(held.key(KeyCode::RightShift) && held.mouse_button(1) && !held.mouse_button(0));
        held.change(Key::Board(Pressed::ShiftRight), false);
        assert!(!held.key(KeyCode::RightShift));
        held.let_go();
        assert!(!held.mouse_button(1));
    }

    #[test]
    fn a_key_goes_down_once_however_long_it_is_held() {
        let mut held = UnityInput::default();
        held.change(Key::Board(Pressed::Enter), true);
        assert!(held.key_down(KeyCode::Return) && held.any_key_down());
        held.end_of_frame();
        held.change(Key::Board(Pressed::Enter), true);
        assert!(!held.key_down(KeyCode::Return) && !held.any_key_down() && held.key(KeyCode::Return));
    }
}
