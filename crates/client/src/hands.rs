use glam::Vec2;
use sf_characters::Input;

use crate::gamepad::{Gamepad, GamepadInput};
use crate::keys::{Bindings, Keys};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GamepadChoice {
    #[default]
    First,
    Device(gilrs::GamepadId),
    None,
}

#[derive(Clone, Copy)]
pub struct HandsSettings {
    pub bindings: Bindings,
    pub gamepad: GamepadChoice,
    pub has_mouse: bool,
}

impl Default for HandsSettings {
    fn default() -> Self {
        Self { bindings: Bindings::default(), gamepad: GamepadChoice::First, has_mouse: true }
    }
}

#[derive(Debug)]
pub struct Hands {
    pub keys: Keys,
    gamepad: Option<Gamepad>,
    has_mouse: bool,
    uses_gamepad: bool,
    allow_mouse: bool,
    mouse: Vec2,
}

impl Hands {
    pub fn new(settings: HandsSettings) -> Self {
        Self {
            keys: Keys::with_bindings(settings.bindings),
            gamepad: match settings.gamepad {
                GamepadChoice::First => Gamepad::new().inspect_err(|error| eprintln!("no gamepad: {error}")).ok(),
                GamepadChoice::Device(id) => Gamepad::on(id).inspect_err(|error| eprintln!("no gamepad: {error}")).ok(),
                GamepadChoice::None => None,
            },
            has_mouse: settings.has_mouse,
            uses_gamepad: false,
            allow_mouse: true,
            mouse: Vec2::ZERO,
        }
    }

    pub fn point_at(&mut self, place: Vec2) {
        self.mouse = place;
    }

    pub fn move_the_mouse(&mut self, pixels: Vec2) {
        const AXIS_PER_PIXEL: f32 = 0.05;
        const MOVED: f32 = 0.1;
        self.uses_gamepad = false;
        self.allow_mouse |= (pixels.x - pixels.y) * AXIS_PER_PIXEL > MOVED;
    }

    pub fn act(&mut self) -> Input {
        let gamepad = self.gamepad.as_mut().map_or(GamepadInput::default(), Gamepad::input);
        if gamepad != GamepadInput::default() {
            self.uses_gamepad = true;
        } else if self.keys.was_used() {
            self.uses_gamepad = false;
        }
        self.allow_mouse &= !self.keys.has_punched_without_the_mouse();
        let input = self.keys.input_with_gamepad(gamepad);
        if !self.has_mouse || self.uses_gamepad {
            return input;
        }
        let mouse = self.allow_mouse.then(|| self.mouse.to_array());
        Input { aim: self.keys.aim(), is_keyboard: true, mouse, ..input }
    }

    pub fn let_go(&mut self) {
        self.keys.let_go();
        self.gamepad.as_mut().into_iter().for_each(Gamepad::let_go);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use winit::keyboard::KeyCode;

    use super::{GamepadChoice, Hands, HandsSettings};
    use crate::keys::Key;

    #[test]
    fn someone_who_punches_with_the_keyboard_aims_with_it_until_the_mouse_moves() {
        let mut hands = Hands::new(HandsSettings { gamepad: GamepadChoice::None, ..HandsSettings::default() });
        hands.point_at(Vec2::new(2.0, 3.0));
        assert_eq!(hands.act().mouse, Some([2.0, 3.0]));
        hands.keys.change(Key::Board(KeyCode::KeyD), true);
        hands.keys.change(Key::Board(KeyCode::KeyC), true);
        let input = hands.act();
        assert_eq!((input.mouse, input.aim, input.is_keyboard), (None, [1.0, 0.0], true));
        hands.move_the_mouse(Vec2::new(1.0, 0.0));
        assert_eq!(hands.act().mouse, None);
        hands.move_the_mouse(Vec2::new(3.0, 0.0));
        assert_eq!(hands.act().mouse, Some([2.0, 3.0]));
    }

    #[test]
    fn who_has_no_mouse_aims_where_they_run() {
        let mut hands =
            Hands::new(HandsSettings { gamepad: GamepadChoice::None, has_mouse: false, ..HandsSettings::default() });
        assert_eq!((hands.act().is_keyboard, hands.act().mouse), (false, None));
    }
}
