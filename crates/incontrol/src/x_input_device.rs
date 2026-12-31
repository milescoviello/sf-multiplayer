use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, RightBumper, RightStickButton,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Start,
};
use std::sync::Arc;

use sf_xinputdotnetpure::{ButtonState, GamePadState, PlayerIndex, StickValue, set_vibration};

use crate::x_input_device_manager::GamePads;
use crate::{DeviceId, InputControlType, InputDevice, InputDeviceClass, InputDeviceStyle, Tick, Vector2};

pub(crate) const DEAD_ZONES: [f32; 2] = [0.2, 0.9];
pub(crate) const ANALOGS: [(InputControlType, &str); 14] = [
    (LeftStickLeft, "Left Stick Left"),
    (LeftStickRight, "Left Stick Right"),
    (LeftStickUp, "Left Stick Up"),
    (LeftStickDown, "Left Stick Down"),
    (RightStickLeft, "Right Stick Left"),
    (RightStickRight, "Right Stick Right"),
    (RightStickUp, "Right Stick Up"),
    (RightStickDown, "Right Stick Down"),
    (LeftTrigger, "Left Trigger"),
    (RightTrigger, "Right Trigger"),
    (DPadUp, "DPad Up"),
    (DPadDown, "DPad Down"),
    (DPadLeft, "DPad Left"),
    (DPadRight, "DPad Right"),
];
const BUTTONS: [(InputControlType, &str); 10] = [
    (Action1, "A"),
    (Action2, "B"),
    (Action3, "X"),
    (Action4, "Y"),
    (LeftBumper, "Left Bumper"),
    (RightBumper, "Right Bumper"),
    (LeftStickButton, "Left Stick Button"),
    (RightStickButton, "Right Stick Button"),
    (Start, "Start"),
    (Back, "Back"),
];
fn vector(StickValue { x, y }: StickValue) -> Vector2 {
    Vector2 { x, y }
}

#[derive(Debug)]
pub struct XInputDevice {
    pub device: InputDevice,
    pub device_index: PlayerIndex,
    owner: Arc<GamePads>,
    state: GamePadState,
}

impl XInputDevice {
    pub(crate) fn new(device_index: PlayerIndex, owner: Arc<GamePads>) -> Self {
        let number = device_index as u32;
        let mut device = InputDevice::new(DeviceId(number), "XInput Controller");
        device.sort_order = number as i32;
        device.meta = format!("XInput Device #{number}");
        device.device_class = InputDeviceClass::Controller;
        device.device_style = InputDeviceStyle::XboxOne;
        for (target, handle) in ANALOGS {
            device.add_analog(target, handle, DEAD_ZONES);
        }
        for (target, handle) in BUTTONS {
            device.add_control(target, handle);
        }
        Self { device, device_index, owner, state: GamePadState::default() }
    }

    pub fn is_connected(&self) -> bool {
        self.state.is_connected
    }

    pub(crate) fn get_state(&mut self) {
        self.state = self.owner.get_state(self.device_index);
    }

    pub fn vibrate(&self, left_motor: f32, right_motor: f32) {
        set_vibration(self.device_index, left_motor, right_motor, self.owner.imports());
    }

    pub(crate) fn update(&mut self, tick: Tick) {
        self.get_state();
        let Self { device, state: GamePadState { buttons, d_pad, thumb_sticks, triggers, .. }, .. } = self;
        device.update_left_stick_with_value(vector(thumb_sticks.left), tick);
        device.update_right_stick_with_value(vector(thumb_sticks.right), tick);
        device.update_with_value(LeftTrigger, triggers.left, tick);
        device.update_with_value(RightTrigger, triggers.right, tick);
        let states = [
            (DPadUp, d_pad.up),
            (DPadDown, d_pad.down),
            (DPadLeft, d_pad.left),
            (DPadRight, d_pad.right),
            (Action1, buttons.a),
            (Action2, buttons.b),
            (Action3, buttons.x),
            (Action4, buttons.y),
            (LeftBumper, buttons.left_shoulder),
            (RightBumper, buttons.right_shoulder),
            (LeftStickButton, buttons.left_stick),
            (RightStickButton, buttons.right_stick),
            (Start, buttons.start),
            (Back, buttons.back),
        ];
        for (target, state) in states {
            device.update_with_state(target, state == ButtonState::Pressed, tick);
        }
        device.commit(tick);
    }
}
