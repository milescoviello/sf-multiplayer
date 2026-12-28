use std::collections::HashSet;

use glam::Vec2;
use sf_characters::Input;
use winit::event::MouseButton;

use crate::gamepad::GamepadInput;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Board(KeyCode),
    Mouse(MouseButton),
}

const LEFT: [Key; 2] = [Key::Board(KeyCode::KeyA), Key::Board(KeyCode::ArrowLeft)];
const RIGHT: [Key; 2] = [Key::Board(KeyCode::KeyD), Key::Board(KeyCode::ArrowRight)];
const UP: [Key; 2] = [Key::Board(KeyCode::KeyW), Key::Board(KeyCode::ArrowUp)];
const DOWN: [Key; 2] = [Key::Board(KeyCode::KeyS), Key::Board(KeyCode::ArrowDown)];
const PUNCH: [Key; 2] = [Key::Mouse(MouseButton::Left), Key::Board(KeyCode::KeyC)];
const THROW: [Key; 2] = [Key::Board(KeyCode::KeyF), Key::Board(KeyCode::KeyB)];
const BLOCK: [Key; 2] = [Key::Mouse(MouseButton::Right), Key::Board(KeyCode::KeyV)];

fn is_zero(vector: [f32; 2]) -> bool {
    vector.iter().all(|value| value.abs() <= f32::EPSILON)
}

#[derive(Debug, Default)]
pub struct Keys {
    held: HashSet<Key>,
    pressed: HashSet<Key>,
}

impl Keys {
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

    pub fn input(&mut self, aim: Vec2) -> Input {
        self.input_with_gamepad(aim, GamepadInput::default())
    }

    pub fn input_with_gamepad(&mut self, aim: Vec2, gamepad: GamepadInput) -> Input {
        let pressed = std::mem::take(&mut self.pressed);
        let is_held = |keys: [Key; 2]| keys.iter().any(|key| self.held.contains(key) || pressed.contains(key));
        let was_pressed = |keys: [Key; 2]| keys.iter().any(|key| pressed.contains(key));
        let stick =
            |more: [Key; 2], less: [Key; 2]| f32::from(u8::from(is_held(more))) - f32::from(u8::from(is_held(less)));
        let movement = [stick(RIGHT, LEFT), stick(UP, DOWN)];
        Input {
            movement: if is_zero(gamepad.movement) { movement } else { gamepad.movement },
            aim: if is_zero(gamepad.aim) { aim.to_array() } else { gamepad.aim },
            jump_pressed: was_pressed(UP) || gamepad.jump_pressed,
            punch_pressed: was_pressed(PUNCH) || gamepad.punch_pressed,
            punch_held: is_held(PUNCH) || gamepad.punch_held,
            throw_pressed: was_pressed(THROW) || gamepad.throw_pressed,
            block_held: is_held(BLOCK) || gamepad.block_held,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use sf_characters::Input;
    use winit::event::MouseButton;
    use winit::keyboard::KeyCode;

    use super::{Key, Keys};
    use crate::gamepad::GamepadInput;

    #[test]
    fn a_held_key_jumps_and_punches_once() {
        let mut keys = Keys::default();
        for key in [Key::Board(KeyCode::KeyW), Key::Board(KeyCode::KeyD), Key::Mouse(MouseButton::Left)] {
            keys.change(key, true);
            keys.change(key, true);
        }
        let first = keys.input(Vec2::X);
        assert_eq!(first.movement, [1.0, 1.0]);
        assert!(first.jump_pressed && first.punch_pressed && !first.block_held);
        assert_eq!(keys.input(Vec2::X), Input { jump_pressed: false, punch_pressed: false, ..first });
        keys.change(Key::Board(KeyCode::KeyA), true);
        assert_eq!(keys.input(Vec2::X).movement, [0.0, 1.0]);
        keys.let_go();
        assert_eq!(keys.input(Vec2::ZERO), Input::default());
    }

    #[test]
    fn a_tap_between_two_frames_still_counts() {
        let mut keys = Keys::default();
        keys.change(Key::Mouse(MouseButton::Left), true);
        keys.change(Key::Mouse(MouseButton::Left), false);
        assert!(keys.input(Vec2::X).punch_pressed);
        assert!(!keys.input(Vec2::X).punch_pressed);
    }

    #[test]
    fn gamepad_axes_override_keyboard_and_mouse() {
        let mut keys = Keys::default();
        keys.change(Key::Board(KeyCode::KeyD), true);
        keys.change(Key::Mouse(MouseButton::Left), true);
        let input = keys.input_with_gamepad(
            Vec2::X,
            GamepadInput {
                movement: [-0.5, 0.25],
                aim: [0.75, -0.5],
                jump_pressed: true,
                punch_pressed: true,
                punch_held: true,
                throw_pressed: true,
                block_held: true,
            },
        );
        assert_eq!(input.movement, [-0.5, 0.25]);
        assert_eq!(input.aim, [0.75, -0.5]);
        assert!(input.jump_pressed && input.punch_pressed && input.throw_pressed && input.block_held);
        let fallback = keys.input_with_gamepad(Vec2::X, GamepadInput::default());
        assert_eq!(fallback.movement, [1.0, 0.0]);
        assert_eq!(fallback.aim, [1.0, 0.0]);
    }
}
