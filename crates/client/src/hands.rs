use sf_characters::Input;
use sf_incontrol::{CharacterActions, InputType};

use crate::inputs::Inputs;

#[derive(Debug)]
pub struct Hands {
    pub actions: CharacterActions,
    pub(crate) allow_mouse: bool,
}

impl Hands {
    pub fn new(actions: CharacterActions) -> Self {
        Self { actions, allow_mouse: true }
    }

    fn choose_the_aim(&mut self, Inputs { manager, unity, .. }: &Inputs) {
        const MOVED: f32 = 0.1;
        if self.actions.punch_or_fire_with_key_board(manager).was_pressed() {
            self.allow_mouse = false;
        }
        let [across, up] = unity.mouse_axes();
        if across + up > MOVED {
            self.allow_mouse = true;
        }
    }

    pub fn act(&mut self, inputs: &Inputs) -> Input {
        let manager = &inputs.manager;
        let is_keyboard = self.actions.input_type(manager) == InputType::Keyboard;
        if is_keyboard {
            self.choose_the_aim(inputs);
        }
        let [movement, aim] = [self.actions.movement(manager), self.actions.aiming(manager)]
            .map(|stick| [stick.value().x, stick.value().y]);
        let fire = self.actions.punch_or_fire(manager);
        Input {
            movement,
            aim,
            jump_pressed: self.actions.jump_was_pressed(manager),
            punch_pressed: fire.was_pressed(),
            punch_held: fire.is_pressed(),
            throw_pressed: self.actions.throw(manager).was_pressed(),
            block_held: self.actions.block(manager).is_pressed(),
            is_keyboard,
            mouse: (is_keyboard && self.allow_mouse).then(|| inputs.under_the_mouse.to_array()),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use sf_characters::Input;
    use sf_game::Preferences;
    use sf_incontrol::CharacterActions;
    use winit::event::MouseButton;
    use winit::keyboard::KeyCode;

    use super::Hands;
    use crate::inputs::Inputs;
    use crate::unity_input::Key;

    const D: Key = Key::Board(KeyCode::KeyD);
    const W: Key = Key::Board(KeyCode::KeyW);
    const C: Key = Key::Board(KeyCode::KeyC);
    const LEFT_BUTTON: Key = Key::Mouse(MouseButton::Left);

    struct Seat {
        inputs: Inputs,
        hands: Hands,
    }

    impl Seat {
        fn new() -> Self {
            let mut inputs = Inputs::without_pads();
            let actions = CharacterActions::create_with_any_bindings(&Preferences::new(), &mut inputs.manager);
            Self { inputs, hands: Hands::new(actions) }
        }

        fn act(&mut self, keys: &[(Key, bool)]) -> Input {
            for (key, is_down) in keys {
                self.inputs.unity.change(*key, *is_down);
            }
            self.inputs.begin_a_frame(1.0 / 60.0);
            self.hands.act(&self.inputs)
        }
    }

    #[test]
    fn a_held_key_jumps_and_punches_once() {
        let mut seat = Seat::new();
        let first = seat.act(&[(W, true), (D, true), (LEFT_BUTTON, true)]);
        assert_eq!(first.movement, [1.0, 1.0]);
        assert!(first.jump_pressed && first.punch_pressed && first.punch_held && !first.block_held);
        assert_eq!(seat.act(&[]), Input { jump_pressed: false, punch_pressed: false, ..first });
        assert_eq!(seat.act(&[(W, false), (D, false), (LEFT_BUTTON, false)]).movement, [0.0; 2]);
    }

    #[test]
    fn someone_who_punches_with_the_keyboard_aims_with_it_until_the_mouse_moves() {
        const SLOWLY: Vec2 = Vec2::new(1.0, 0.0);
        const FAST: Vec2 = Vec2::new(3.0, 0.0);
        let mut seat = Seat::new();
        seat.inputs.under_the_mouse = Vec2::new(2.0, 3.0);
        assert_eq!(seat.act(&[]).mouse, Some([2.0, 3.0]));
        let input = seat.act(&[(C, true), (D, true)]);
        assert_eq!((input.mouse, input.aim, input.is_keyboard), (None, [1.0, 0.0], true));
        seat.inputs.unity.move_the_mouse(SLOWLY);
        assert_eq!(seat.act(&[]).mouse, None);
        seat.inputs.unity.move_the_mouse(FAST);
        assert_eq!(seat.act(&[]).mouse, Some([2.0, 3.0]));
    }

    #[test]
    fn a_second_one_on_the_keyboard_takes_the_arrows() {
        use crate::controller_handler::ControllerHandler;
        const UP: Key = Key::Board(KeyCode::ArrowUp);
        const RIGHT_SHIFT: Key = Key::Board(KeyCode::ShiftRight);
        let (mut inputs, mut players) = (Inputs::without_pads(), ControllerHandler::default());
        let mut act = |keys: &[(Key, bool)]| {
            for (key, is_down) in keys {
                inputs.unity.change(*key, *is_down);
            }
            inputs.begin_a_frame(1.0 / 60.0);
            players.update(false, 4, &mut inputs, &Preferences::new());
            inputs.unity.end_of_frame();
            players.players.iter_mut().map(|player| player.hands.act(&inputs).movement).collect::<Vec<_>>()
        };
        act(&[(UP, true)]);
        assert_eq!(act(&[]), [[0.0, 1.0]], "alone, the arrows are the first one's");
        act(&[(UP, false), (RIGHT_SHIFT, true)]);
        act(&[(RIGHT_SHIFT, false)]);
        assert_eq!(act(&[(UP, true), (D, true)]), [[1.0, 0.0], [0.0, 1.0]]);
    }
}
