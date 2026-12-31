use crate::utility::{absolute_is_over_threshold, mathf_max};
use crate::{
    ActionIndex, DeviceId, InputControlType, InputDevice, InputError, InputManager, PlayerActionSetId, Tick,
    TwoAxisActionIndex, TwoAxisInputControl, Vector2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Action1,
    Action2,
    Action3,
    Action4,
}

impl From<Button> for InputControlType {
    fn from(button: Button) -> Self {
        match button {
            Button::Action1 => Self::Action1,
            Button::Action2 => Self::Action2,
            Button::Action3 => Self::Action3,
            Button::Action4 => Self::Action4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct InControlInputModule {
    pub submit_button: Button,
    pub cancel_button: Button,
    pub submit_action: Option<(PlayerActionSetId, ActionIndex)>,
    pub cancel_action: Option<(PlayerActionSetId, ActionIndex)>,
    pub move_action: Option<(PlayerActionSetId, TwoAxisActionIndex)>,
    pub device: Option<DeviceId>,
    moved_by_action: Option<Vector2>,
    pub analog_move_threshold: f32,
    pub move_repeat_first_duration: f32,
    pub move_repeat_delay_duration: f32,
    pub allow_mouse_input: bool,
    pub focus_on_mouse_hover: bool,
    this_mouse_position: Vector2,
    last_mouse_position: Vector2,
    this_vector_state: Vector2,
    last_vector_state: Vector2,
    this_submit_state: bool,
    last_submit_state: bool,
    this_cancel_state: bool,
    last_cancel_state: bool,
    next_move_repeat_time: f32,
    last_vector_pressed_time: f32,
    direction: TwoAxisInputControl,
}

impl Default for InControlInputModule {
    fn default() -> Self {
        let mut direction = TwoAxisInputControl::default();
        let analog_move_threshold = 0.5;
        direction.set_state_threshold(analog_move_threshold);
        Self {
            submit_button: Button::Action1,
            cancel_button: Button::Action2,
            submit_action: None,
            cancel_action: None,
            move_action: None,
            device: None,
            moved_by_action: None,
            analog_move_threshold,
            move_repeat_first_duration: 0.8,
            move_repeat_delay_duration: 0.1,
            allow_mouse_input: true,
            focus_on_mouse_hover: false,
            this_mouse_position: Vector2::ZERO,
            last_mouse_position: Vector2::ZERO,
            this_vector_state: Vector2::ZERO,
            last_vector_state: Vector2::ZERO,
            this_submit_state: false,
            last_submit_state: false,
            this_cancel_state: false,
            last_cancel_state: false,
            next_move_repeat_time: 0.0,
            last_vector_pressed_time: 0.0,
            direction,
        }
    }
}

impl InControlInputModule {
    pub fn vector_state(&self) -> Vector2 {
        self.this_vector_state
    }

    pub fn device<'a>(&self, manager: &'a InputManager) -> Option<&'a InputDevice> {
        self.device.map_or_else(|| manager.active_device(), |id| manager.device(id))
    }

    pub fn read_the_actions(&mut self, manager: &InputManager) -> [bool; 2] {
        self.moved_by_action = self.move_action.and_then(|(set, action)| {
            let set = manager.player_action_set(set)?;
            Some(set.two_axis_action(action).value())
        });
        let is_pressed = |action: Option<(PlayerActionSetId, ActionIndex)>, button: Button| {
            if let Some((set, action)) = action {
                return manager.player_action_set(set).is_some_and(|set| set.action(action).is_pressed());
            }
            let control = self.device(manager).and_then(|device| device.get_control(button.into()));
            control.is_some_and(|control| control.is_pressed())
        };
        [is_pressed(self.submit_action, self.submit_button), is_pressed(self.cancel_action, self.cancel_button)]
    }

    pub fn vector_has_changed(&self) -> bool {
        !self.this_vector_state.is_the_same_as(self.last_vector_state)
    }

    fn vector_is_pressed(&self) -> bool {
        !self.this_vector_state.is_the_same_as(Vector2::ZERO)
    }

    pub fn vector_was_pressed(&self, realtime_since_startup: f32) -> bool {
        self.vector_is_pressed()
            && (realtime_since_startup > self.next_move_repeat_time
                || self.last_vector_state.is_the_same_as(Vector2::ZERO))
    }

    pub fn submit_was_pressed(&self) -> bool {
        self.this_submit_state && !self.last_submit_state
    }

    pub fn cancel_was_pressed(&self) -> bool {
        self.this_cancel_state && !self.last_cancel_state
    }

    fn mouse_has_moved(&self) -> bool {
        let (this, last) = (self.this_mouse_position, self.last_mouse_position);
        Vector2 { x: this.x - last.x, y: this.y - last.y }.sqr_magnitude() as f32 > 0.0
    }

    pub fn update_module(&mut self, mouse_position: Vector2) {
        self.last_mouse_position = std::mem::replace(&mut self.this_mouse_position, mouse_position);
    }

    pub fn should_activate_module(
        &mut self,
        device: [bool; 2],
        realtime_since_startup: f32,
        mouse_button_is_pressed: bool,
    ) -> bool {
        self.update_input_state(device, realtime_since_startup);
        self.submit_was_pressed()
            || self.cancel_was_pressed()
            || self.vector_was_pressed(realtime_since_startup)
            || self.allow_mouse_input && (self.mouse_has_moved() || mouse_button_is_pressed)
    }

    pub fn activate_module(&mut self, mouse_position: Vector2) {
        (self.this_mouse_position, self.last_mouse_position) = (mouse_position, mouse_position);
    }

    pub fn update(&mut self, device: &TwoAxisInputControl, tick: Tick) -> Result<(), InputError> {
        self.direction.filter(device, tick)
    }

    fn update_input_state(&mut self, [submit, cancel]: [bool; 2], realtime_since_startup: f32) {
        const SECONDS_WITHOUT_A_PRESS: f32 = 0.1;
        self.last_vector_state = self.this_vector_state;
        let Vector2 { x, y } = self.moved_by_action.unwrap_or_else(|| self.direction.value());
        let whole = |part: f32| {
            let is_over = absolute_is_over_threshold(part, self.analog_move_threshold);
            if is_over { 1.0_f32.copysign(part) } else { 0.0 }
        };
        self.this_vector_state = Vector2 { x: whole(x), y: whole(y) };
        if self.vector_is_pressed() {
            if self.last_vector_state.is_the_same_as(Vector2::ZERO) {
                let since = f64::from(self.last_vector_pressed_time) + f64::from(SECONDS_WITHOUT_A_PRESS);
                let is_new = f64::from(realtime_since_startup) > since;
                self.next_move_repeat_time = realtime_since_startup
                    + if is_new { self.move_repeat_first_duration } else { self.move_repeat_delay_duration };
            }
            self.last_vector_pressed_time = realtime_since_startup;
        } else {
            self.next_move_repeat_time = 0.0;
        }
        self.last_submit_state = std::mem::replace(&mut self.this_submit_state, submit);
        self.last_cancel_state = std::mem::replace(&mut self.this_cancel_state, cancel);
    }

    pub fn set_vector_repeat_timer(&mut self, realtime_since_startup: f32) {
        self.next_move_repeat_time =
            mathf_max(self.next_move_repeat_time, realtime_since_startup + self.move_repeat_delay_duration);
    }
}
