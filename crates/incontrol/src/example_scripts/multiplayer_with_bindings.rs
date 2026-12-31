use sf_physics::math::Vec3;

use super::multiplayer_basic::{MAX_PLAYERS, places, show_the_players};
use super::{GLASS, Gui, Look, Spin, first_color};
use crate::{
    ActionIndex, BindingSource, Color, DeviceId, Directions, InputControlType, InputManager, Key, PlayerAction,
    PlayerActionSet, PlayerActionSetId, TwoAxisActionIndex,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerActions {
    pub set: PlayerActionSetId,
    colors: [ActionIndex; 4],
    directions: [ActionIndex; 4],
    rotate: TwoAxisActionIndex,
}

impl PlayerActions {
    fn new(manager: &mut InputManager) -> Self {
        let mut set = PlayerActionSet::default();
        let colors = ["Green", "Red", "Blue", "Yellow"].map(|name| set.create_player_action(name, manager));
        let directions = ["Left", "Right", "Up", "Down"].map(|name| set.create_player_action(name, manager));
        let [negative_x, positive_x, positive_y, negative_y] = directions;
        let rotate = set.create_two_axis_player_action(Directions { negative_x, positive_x, negative_y, positive_y });
        Self { set: manager.attach_player_action_set(set), colors, directions, rotate }
    }

    fn bind<T: Copy + Into<BindingSource>>(self, manager: &mut InputManager, colors: [T; 4], directions: &[[T; 4]]) {
        let Some(set) = manager.player_action_set_mut(self.set) else { return };
        let directions = directions.iter().flat_map(|all| self.directions.into_iter().zip(*all));
        for (action, source) in self.colors.into_iter().zip(colors).chain(directions) {
            set.action_mut(action).add_default_binding(source);
        }
    }

    pub fn create_with_keyboard_bindings(manager: &mut InputManager) -> Self {
        let own = Self::new(manager);
        let arrows = [Key::LeftArrow, Key::RightArrow, Key::UpArrow, Key::DownArrow];
        own.bind(manager, [Key::A, Key::S, Key::D, Key::F], &[arrows]);
        own
    }

    pub fn create_with_joystick_bindings(manager: &mut InputManager) -> Self {
        use InputControlType::{
            Action1, Action2, Action3, Action4, DPadDown, DPadLeft, DPadRight, DPadUp, LeftStickDown, LeftStickLeft,
            LeftStickRight, LeftStickUp,
        };
        let own = Self::new(manager);
        let stick = [LeftStickLeft, LeftStickRight, LeftStickUp, LeftStickDown];
        let pad = [DPadLeft, DPadRight, DPadUp, DPadDown];
        own.bind(manager, [Action1, Action2, Action3, Action4], &[stick, pad]);
        own
    }

    fn of_the_colors(self, manager: &InputManager, is: fn(&PlayerAction) -> bool) -> [bool; 4] {
        let set = manager.player_action_set(self.set);
        self.colors.map(|action| set.is_some_and(|set| is(set.action(action))))
    }

    fn device(self, manager: &InputManager) -> Option<DeviceId> {
        manager.player_action_set(self.set).and_then(|set| set.device)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerWithBindings {
    pub position: Vec3,
    pub actions: Option<PlayerActions>,
}

impl PlayerWithBindings {
    pub fn on_disable(&self, manager: &mut InputManager) {
        if let Some(actions) = self.actions {
            manager.detach_player_action_set(actions.set);
        }
    }

    pub fn update(&self, manager: &InputManager, delta_time: f32) -> Look {
        let Some(actions) = self.actions else { return Look { spin: None, color: GLASS } };
        let set = manager.player_action_set(actions.set);
        let lean = set.map_or_else(Default::default, |set| set.two_axis_action(actions.rotate).value());
        Look { spin: Some(Spin::new(delta_time, lean.x, lean.y)), color: Self::get_color_from_input(actions, manager) }
    }

    fn get_color_from_input(actions: PlayerActions, manager: &InputManager) -> Color {
        first_color(actions.of_the_colors(manager, |action| action.is_pressed()))
    }
}

#[derive(Clone, Debug)]
pub struct PlayerManagerWithBindings {
    player_positions: Vec<Vec3>,
    pub players: Vec<PlayerWithBindings>,
    keyboard_listener: PlayerActions,
    joystick_listener: PlayerActions,
}

impl PlayerManagerWithBindings {
    pub fn on_enable(manager: &mut InputManager) -> Self {
        Self {
            player_positions: places(),
            players: Vec::with_capacity(MAX_PLAYERS),
            keyboard_listener: PlayerActions::create_with_keyboard_bindings(manager),
            joystick_listener: PlayerActions::create_with_joystick_bindings(manager),
        }
    }

    pub fn on_disable(&self, manager: &mut InputManager) {
        manager.detach_player_action_set(self.joystick_listener.set);
        manager.detach_player_action_set(self.keyboard_listener.set);
    }

    pub fn update(&mut self, manager: &mut InputManager) {
        if join_button_was_pressed_on_listener(self.joystick_listener, manager) {
            let device = manager.active_device().map_or(DeviceId::OF_NO_DEVICE, |device| device.id);
            if self.there_is_no_player_using_joystick(device, manager) {
                self.create_player(Some(device), manager);
            }
        }
        if join_button_was_pressed_on_listener(self.keyboard_listener, manager)
            && self.there_is_no_player_using_keyboard()
        {
            self.create_player(None, manager);
        }
    }

    fn find_player_using_joystick(&self, device: DeviceId, manager: &InputManager) -> Option<usize> {
        let uses = |player: &PlayerWithBindings| player.actions.and_then(|own| own.device(manager)) == Some(device);
        self.players.iter().position(uses)
    }

    fn there_is_no_player_using_joystick(&self, device: DeviceId, manager: &InputManager) -> bool {
        self.find_player_using_joystick(device, manager).is_none()
    }

    fn find_player_using_keyboard(&self) -> Option<usize> {
        self.players.iter().position(|player| self.uses_the_keyboard(player))
    }

    fn there_is_no_player_using_keyboard(&self) -> bool {
        self.find_player_using_keyboard().is_none()
    }

    pub fn on_device_detached(&mut self, device: DeviceId, manager: &InputManager) {
        if let Some(player) = self.find_player_using_joystick(device, manager) {
            self.remove_player(player);
        }
    }

    fn create_player(&mut self, device: Option<DeviceId>, manager: &mut InputManager) {
        if self.players.len() >= MAX_PLAYERS {
            return;
        }
        let position = self.player_positions.remove(0);
        let mut actions = self.keyboard_listener;
        if device.is_some() {
            actions = PlayerActions::create_with_joystick_bindings(manager);
            if let Some(set) = manager.player_action_set_mut(actions.set) {
                set.device = device;
            }
        }
        self.players.push(PlayerWithBindings { position, actions: Some(actions) });
    }

    fn remove_player(&mut self, player: usize) {
        let player = self.players.remove(player);
        self.player_positions.insert(0, player.position);
    }

    pub fn uses_the_keyboard(&self, player: &PlayerWithBindings) -> bool {
        player.actions == Some(self.keyboard_listener)
    }

    pub fn on_gui(&self, gui: &mut impl Gui) {
        show_the_players(self.players.len(), "Press a button or a/s/d/f key to join!", gui);
    }
}

fn join_button_was_pressed_on_listener(actions: PlayerActions, manager: &InputManager) -> bool {
    actions.of_the_colors(manager, |action| action.was_pressed()).contains(&true)
}
