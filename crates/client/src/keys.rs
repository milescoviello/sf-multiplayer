use std::collections::HashSet;

use sf_characters::Input;
use winit::event::MouseButton;

use crate::gamepad::GamepadInput;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Board(KeyCode),
    Mouse(MouseButton),
}

const LEFT: &[Key] = &[Key::Board(KeyCode::KeyA), Key::Board(KeyCode::ArrowLeft)];
const RIGHT: &[Key] = &[Key::Board(KeyCode::KeyD), Key::Board(KeyCode::ArrowRight)];
const UP: &[Key] = &[Key::Board(KeyCode::KeyW), Key::Board(KeyCode::ArrowUp)];
const DOWN: &[Key] = &[Key::Board(KeyCode::KeyS), Key::Board(KeyCode::ArrowDown)];
const PUNCH: &[Key] = &[Key::Mouse(MouseButton::Left), Key::Board(KeyCode::KeyC)];
const THROW: &[Key] = &[Key::Board(KeyCode::KeyF), Key::Board(KeyCode::KeyB)];
const BLOCK: &[Key] = &[Key::Mouse(MouseButton::Right), Key::Board(KeyCode::KeyV)];

const LOCAL_LEFT: &[Key] = &[Key::Board(KeyCode::KeyA)];
const LOCAL_RIGHT: &[Key] = &[Key::Board(KeyCode::KeyD)];
const LOCAL_UP: &[Key] = &[Key::Board(KeyCode::KeyW)];
const LOCAL_DOWN: &[Key] = &[Key::Board(KeyCode::KeyS)];
const LOCAL_PUNCH: &[Key] = &[Key::Mouse(MouseButton::Left), Key::Board(KeyCode::KeyC)];
const LOCAL_THROW: &[Key] = &[Key::Board(KeyCode::KeyF)];
const LOCAL_BLOCK: &[Key] = &[Key::Mouse(MouseButton::Right), Key::Board(KeyCode::KeyV)];

const SECOND_LEFT: &[Key] = &[Key::Board(KeyCode::ArrowLeft)];
const SECOND_RIGHT: &[Key] = &[Key::Board(KeyCode::ArrowRight)];
const SECOND_UP: &[Key] = &[Key::Board(KeyCode::ArrowUp)];
const SECOND_DOWN: &[Key] = &[Key::Board(KeyCode::ArrowDown)];
const SECOND_PUNCH: &[Key] = &[Key::Board(KeyCode::ShiftRight)];
const SECOND_THROW: &[Key] = &[Key::Board(KeyCode::ControlRight)];
const SECOND_BLOCK: &[Key] = &[Key::Board(KeyCode::AltRight)];

#[derive(Clone, Copy, Debug)]
pub struct Bindings {
    pub left: &'static [Key],
    pub right: &'static [Key],
    pub up: &'static [Key],
    pub down: &'static [Key],
    pub punch: &'static [Key],
    pub throw: &'static [Key],
    pub block: &'static [Key],
}

impl Default for Bindings {
    fn default() -> Self {
        Self { left: LEFT, right: RIGHT, up: UP, down: DOWN, punch: PUNCH, throw: THROW, block: BLOCK }
    }
}

impl Bindings {
    pub fn local_first() -> Self {
        Self {
            left: LOCAL_LEFT,
            right: LOCAL_RIGHT,
            up: LOCAL_UP,
            down: LOCAL_DOWN,
            punch: LOCAL_PUNCH,
            throw: LOCAL_THROW,
            block: LOCAL_BLOCK,
        }
    }

    pub fn local_second() -> Self {
        Self {
            left: SECOND_LEFT,
            right: SECOND_RIGHT,
            up: SECOND_UP,
            down: SECOND_DOWN,
            punch: SECOND_PUNCH,
            throw: SECOND_THROW,
            block: SECOND_BLOCK,
        }
    }

    pub fn none() -> Self {
        Self { left: &[], right: &[], up: &[], down: &[], punch: &[], throw: &[], block: &[] }
    }
}

pub(crate) fn is_zero(vector: [f32; 2]) -> bool {
    vector.iter().all(|value| value.abs() <= f32::EPSILON)
}

#[derive(Debug)]
pub struct Keys {
    held: HashSet<Key>,
    pressed: HashSet<Key>,
    bindings: Bindings,
}

impl Default for Keys {
    fn default() -> Self {
        Self::with_bindings(Bindings::default())
    }
}

impl Keys {
    pub fn with_bindings(bindings: Bindings) -> Self {
        Self { held: HashSet::new(), pressed: HashSet::new(), bindings }
    }

    pub fn change(&mut self, key: Key, is_down: bool) {
        if !is_down {
            self.held.remove(&key);
        } else if self.held.insert(key) {
            self.pressed.insert(key);
        }
    }

    pub fn let_go(&mut self) {
        self.held.clear();
        self.pressed.clear();
    }

    pub fn movement(&self) -> [f32; 2] {
        let is_held = |keys: &[Key]| keys.iter().any(|key| self.held.contains(key) || self.pressed.contains(key));
        let stick =
            |more: &[Key], less: &[Key]| f32::from(u8::from(is_held(more))) - f32::from(u8::from(is_held(less)));
        [stick(self.bindings.right, self.bindings.left), stick(self.bindings.up, self.bindings.down)]
    }

    pub fn was_used(&self) -> bool {
        !self.pressed.is_empty()
    }

    pub fn has_punched_without_the_mouse(&self) -> bool {
        self.pressed.contains(&Key::Board(KeyCode::KeyC))
    }

    pub fn aim(&self) -> [f32; 2] {
        let part = |key: KeyCode| f32::from(u8::from(self.held.contains(&Key::Board(key))));
        [part(KeyCode::KeyD) - part(KeyCode::KeyA), part(KeyCode::KeyW) - part(KeyCode::KeyS)]
    }

    pub fn input(&mut self) -> Input {
        self.input_with_gamepad(GamepadInput::default())
    }

    pub fn input_with_gamepad(&mut self, gamepad: GamepadInput) -> Input {
        let pressed = std::mem::take(&mut self.pressed);
        let is_held = |keys: &[Key]| keys.iter().any(|key| self.held.contains(key) || pressed.contains(key));
        let was_pressed = |keys: &[Key]| keys.iter().any(|key| pressed.contains(key));
        let stick =
            |more: &[Key], less: &[Key]| f32::from(u8::from(is_held(more))) - f32::from(u8::from(is_held(less)));
        let bindings = self.bindings;
        let movement = [stick(bindings.right, bindings.left), stick(bindings.up, bindings.down)];
        Input {
            movement: if is_zero(gamepad.movement) { movement } else { gamepad.movement },
            aim: gamepad.aim,
            jump_pressed: was_pressed(bindings.up) || gamepad.jump_pressed,
            punch_pressed: was_pressed(bindings.punch) || gamepad.punch_pressed,
            punch_held: is_held(bindings.punch) || gamepad.punch_held,
            throw_pressed: was_pressed(bindings.throw) || gamepad.throw_pressed,
            block_held: is_held(bindings.block) || gamepad.block_held,
            is_keyboard: false,
            mouse: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_characters::Input;
    use winit::event::MouseButton;
    use winit::keyboard::KeyCode;

    use super::{Bindings, Key, Keys};
    use crate::gamepad::GamepadInput;

    #[test]
    fn a_held_key_jumps_and_punches_once() {
        let mut keys = Keys::default();
        for key in [Key::Board(KeyCode::KeyW), Key::Board(KeyCode::KeyD), Key::Mouse(MouseButton::Left)] {
            keys.change(key, true);
            keys.change(key, true);
        }
        let first = keys.input();
        assert_eq!(first.movement, [1.0, 1.0]);
        assert!(first.jump_pressed && first.punch_pressed && !first.block_held);
        assert_eq!(keys.input(), Input { jump_pressed: false, punch_pressed: false, ..first });
        keys.change(Key::Board(KeyCode::KeyA), true);
        assert_eq!(keys.input().movement, [0.0, 1.0]);
        keys.let_go();
        assert_eq!(keys.input(), Input::default());
    }

    #[test]
    fn a_tap_between_two_frames_still_counts() {
        let mut keys = Keys::default();
        keys.change(Key::Mouse(MouseButton::Left), true);
        keys.change(Key::Mouse(MouseButton::Left), false);
        assert!(keys.input().punch_pressed);
        assert!(!keys.input().punch_pressed);
    }

    #[test]
    fn local_players_use_separate_keys() {
        let mut first = Keys::with_bindings(Bindings::local_first());
        let mut second = Keys::with_bindings(Bindings::local_second());
        first.change(Key::Board(KeyCode::ArrowRight), true);
        second.change(Key::Board(KeyCode::ArrowRight), true);
        assert_eq!(first.input().movement, [0.0, 0.0]);
        assert_eq!(second.input().movement, [1.0, 0.0]);
        first.change(Key::Board(KeyCode::KeyD), true);
        second.change(Key::Board(KeyCode::KeyD), true);
        assert_eq!(first.input().movement, [1.0, 0.0]);
        second.change(Key::Board(KeyCode::ArrowRight), false);
        assert_eq!(second.input().movement, [0.0, 0.0]);
        second.change(Key::Board(KeyCode::ShiftRight), true);
        assert!(second.input().punch_pressed);
        assert!(!first.input().punch_pressed);
    }

    #[test]
    fn gamepad_axes_override_keyboard_and_mouse() {
        let mut keys = Keys::default();
        keys.change(Key::Board(KeyCode::KeyD), true);
        keys.change(Key::Mouse(MouseButton::Left), true);
        let input = keys.input_with_gamepad(GamepadInput {
            movement: [-0.5, 0.25],
            aim: [0.75, -0.5],
            jump_pressed: true,
            punch_pressed: true,
            punch_held: true,
            throw_pressed: true,
            block_held: true,
        });
        assert_eq!(input.movement, [-0.5, 0.25]);
        assert_eq!(input.aim, [0.75, -0.5]);
        assert!(input.jump_pressed && input.punch_pressed && input.throw_pressed && input.block_held);
        let fallback = keys.input();
        assert_eq!(fallback.movement, [1.0, 0.0]);
    }
}
