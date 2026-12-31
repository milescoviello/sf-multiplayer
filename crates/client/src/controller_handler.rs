use sf_game::{Device, Preferences};
use sf_incontrol::{
    CharacterActions, DeviceId, Input, InputDevice, InputManager, InputType, Key, KeyCode, PlayerActions,
    is_any_keybind_pressed,
};

use crate::hands::Hands;
use crate::inputs::Inputs;

const IGNORED_ANY_KEYS: [KeyCode; 3] = [KeyCode::LeftShift, KeyCode::RightShift, KeyCode::Tab];
const JOIN_KEYS: [KeyCode; 7] = [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D, KeyCode::C, KeyCode::V, KeyCode::B];

pub const SECOND_ON_THE_KEYBOARD: Device = Device::Gamepad(usize::MAX);
const KEYS_OF_THE_SECOND: [(PlayerActions, Key); 8] = [
    (PlayerActions::Left, Key::LeftArrow),
    (PlayerActions::Right, Key::RightArrow),
    (PlayerActions::Up, Key::UpArrow),
    (PlayerActions::Down, Key::DownArrow),
    (PlayerActions::Jump, Key::UpArrow),
    (PlayerActions::Attack, Key::RightShift),
    (PlayerActions::Throw, Key::RightControl),
    (PlayerActions::Block, Key::RightAlt),
];

#[derive(Debug)]
pub struct Controller {
    pub device: Device,
    pub hands: Hands,
}

#[derive(Debug, Default)]
pub struct ControllerHandler {
    pub players: Vec<Controller>,
    pub expects_somebody_on_the_keyboard: bool,
}

fn is_pressing_key_board_button(preferences: &Preferences, input: &impl Input) -> bool {
    is_any_keybind_pressed(&IGNORED_ANY_KEYS, preferences, input)
        || JOIN_KEYS.iter().any(|key| input.key_went_down(*key))
}

fn join_button_was_pressed_on_device(input_device: &InputDevice) -> bool {
    input_device.any_button_is_pressed()
}

fn number_of(device: DeviceId) -> Device {
    Device::Gamepad(device.number() as usize)
}

fn assign_new_device(
    input_device: Option<DeviceId>,
    keyboard: bool,
    preferences: &Preferences,
    manager: &mut InputManager,
) -> CharacterActions {
    let actions = if keyboard {
        CharacterActions::create_with_key_board_mouse_bindings(preferences, manager)
    } else {
        CharacterActions::create_with_controller_bindings(manager)
    };
    actions.set_mut(manager).device = input_device;
    actions
}

impl ControllerHandler {
    pub fn update(
        &mut self,
        is_network_match: bool,
        seats: usize,
        inputs: &mut Inputs,
        preferences: &Preferences,
    ) -> Vec<Device> {
        if is_network_match {
            return vec![];
        }
        let Inputs { manager, unity, .. } = inputs;
        let is_expected = std::mem::take(&mut self.expects_somebody_on_the_keyboard);
        if (is_expected || is_pressing_key_board_button(preferences, unity))
            && self.there_is_no_player_on_key_board(manager)
        {
            return self.create_player(seats, None, preferences, manager).into_iter().collect();
        }
        let pressed = manager.devices().filter(|device| join_button_was_pressed_on_device(device));
        let pressed: Vec<DeviceId> = pressed.map(|device| device.id).collect();
        let mut joined = vec![];
        for device in pressed {
            if self.there_is_no_player_using_device(number_of(device)) {
                joined.extend(self.create_player(seats, Some(device), preferences, manager));
            }
        }
        joined.extend(self.let_a_second_one_join(seats, inputs));
        joined
    }

    fn create_player(
        &mut self,
        seats: usize,
        input_device: Option<DeviceId>,
        preferences: &Preferences,
        manager: &mut InputManager,
    ) -> Option<Device> {
        if self.players.len() >= seats {
            return None;
        }
        let device = input_device.map_or(Device::Keyboard, number_of);
        let actions = assign_new_device(input_device, input_device.is_none(), preferences, manager);
        self.players.push(Controller { device, hands: Hands::new(actions) });
        Some(device)
    }

    fn let_a_second_one_join(&mut self, seats: usize, inputs: &mut Inputs) -> Option<Device> {
        let first = self.players.iter().find(|player| player.device == Device::Keyboard)?;
        if !self.there_is_no_player_using_device(SECOND_ON_THE_KEYBOARD) {
            first.hands.actions.remove_keys(&KEYS_OF_THE_SECOND, &mut inputs.manager);
            return None;
        }
        if !inputs.unity.key_down(KeyCode::RightShift) || self.players.len() >= seats {
            return None;
        }
        let actions = CharacterActions::create_with_keys(&KEYS_OF_THE_SECOND, &mut inputs.manager);
        self.players.push(Controller { device: SECOND_ON_THE_KEYBOARD, hands: Hands::new(actions) });
        Some(SECOND_ON_THE_KEYBOARD)
    }

    fn find_player_using_device(&self, device: Device) -> Option<usize> {
        self.players.iter().position(|player| player.device == device)
    }

    fn there_is_no_player_on_key_board(&self, manager: &InputManager) -> bool {
        self.players.iter().all(|player| player.hands.actions.input_type(manager) != InputType::Keyboard)
    }

    fn there_is_no_player_using_device(&self, device: Device) -> bool {
        self.find_player_using_device(device).is_none()
    }

    pub fn on_device_detached(
        &mut self,
        is_network_match: bool,
        device: DeviceId,
        manager: &mut InputManager,
    ) -> Option<Device> {
        if is_network_match {
            return None;
        }
        let player = self.find_player_using_device(number_of(device))?;
        Some(self.remove_player(player, manager))
    }

    pub fn remove_player(&mut self, player: usize, manager: &mut InputManager) -> Device {
        let Controller { device, hands } = self.players.remove(player);
        hands.actions.destroy(manager);
        device
    }

    pub fn active_players(&mut self) -> Vec<&mut CharacterActions> {
        self.players.iter_mut().map(|player| &mut player.hands.actions).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_game::invented::files;
    use sf_game::{Controls, Device, Game, MAX_PLAYERS, Preferences};
    use sf_incontrol::CharacterActions;
    use sf_xinputdotnetpure::{ButtonsConstants, GamePad, RawState};
    use winit::event::MouseButton;
    use winit::keyboard::KeyCode;

    use super::ControllerHandler;
    use crate::answers::{compare, list, yes};
    use crate::hands::Hands;
    use crate::inputs::Inputs;
    use crate::unity_input::Key;

    const HELD: [KeyCode; 8] = [
        KeyCode::KeyW,
        KeyCode::ShiftLeft,
        KeyCode::Tab,
        KeyCode::KeyC,
        KeyCode::ArrowUp,
        KeyCode::Space,
        KeyCode::KeyF,
        KeyCode::KeyG,
    ];
    const DOWN: [KeyCode; 9] = [
        KeyCode::KeyW,
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::KeyC,
        KeyCode::KeyV,
        KeyCode::KeyB,
        KeyCode::KeyF,
        KeyCode::Enter,
    ];
    const MOUSE: [MouseButton; 3] = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];

    #[test]
    fn players_join_and_leave_as_in_the_game() {
        let files = Arc::new(files());
        compare("ControllerHandler", |dice, answers| {
            dice.roll(1_000_000);
            let mut game = Game::new(Arc::clone(&files), 1).expect("a start scene");
            let mut own = ControllerHandler::default();
            let mut inputs = Inputs::without_pads();
            inputs.manager.x_input_device_manager().expect("Windows has the library").stop_worker();
            let pads = dice.roll(4) as usize;
            answers.say(yes(
                Hands::new(CharacterActions::create_with_controller_bindings(&mut inputs.manager)).allow_mouse
            ));
            for _ in 0..25 {
                let is_network_match = dice.one_in(12);
                inputs.unity.let_go();
                inputs.unity.end_of_frame();
                let mut keys = vec![];
                if dice.one_in(5) {
                    keys.push(Key::Board(dice.of(&HELD)));
                }
                if dice.one_in(8) {
                    keys.push(Key::Mouse(dice.of(&MOUSE)));
                }
                if dice.one_in(8) {
                    keys.push(Key::Board(dice.of(&DOWN)));
                }
                for key in keys {
                    inputs.unity.change(key, true);
                }
                let mut states = [None; 4];
                for state in &mut states[..pads] {
                    let buttons = if dice.one_in(6) { ButtonsConstants::A as u16 } else { 0 };
                    let thumb_lx = if dice.one_in(3) { -i16::MAX } else { 0 };
                    let gamepad = GamePad { buttons, thumb_lx, ..GamePad::default() };
                    *state = Some(RawState { packet_number: 0, gamepad });
                }
                inputs.unity.plug_in(states);
                inputs.manager.x_input_device_manager().expect("Windows has the library").ask();
                inputs.begin_a_frame(1.0 / 64.0);
                let pressed = own.update(is_network_match, MAX_PLAYERS, &mut inputs, &Preferences::new());
                for _ in &pressed {
                    answers.say("collides yes");
                }
                game.frame(1.0 / 64.0, &Controls { pressed, inputs: vec![] });
                if pads > 0 && dice.one_in(6) {
                    let pad = inputs.manager.devices().nth(dice.roll(pads as u32) as usize).expect("a pad").id;
                    if let Some(gone) = own.on_device_detached(is_network_match, pad, &mut inputs.manager) {
                        game.detach_device(gone);
                        answers.say("refreshes the wins");
                    }
                }
                let players = game.controller_handler.players.iter().zip(&own.players).map(|(player, held)| {
                    assert_eq!(player.device, held.device);
                    let device = match held.device {
                        Device::Gamepad(pad) => format!("pad{pad}"),
                        _ => "none".into(),
                    };
                    format!("{}:{device}:{:?}", player.player_id, held.hands.actions.input_type(&inputs.manager))
                });
                answers.say(list(players));
                let alive = game.manager.players_alive.iter();
                let alive = alive.filter_map(|fighter| Some(game.controller_handler.player(*fighter)?.player_id));
                answers.say(format_args!("{} {}", own.active_players().len(), list(alive)));
            }
        });
    }
}
