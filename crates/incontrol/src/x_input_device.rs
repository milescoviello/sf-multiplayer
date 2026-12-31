use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, RightBumper, RightStickButton,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Start,
};
use crate::{
    DeviceId, GamePadButton, GamePadState, Input, InputControlType, InputDevice, InputDeviceClass, InputDeviceStyle,
    Tick,
};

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
const PRESSED_BY: [(InputControlType, GamePadButton); 14] = [
    (DPadUp, GamePadButton::DPadUp),
    (DPadDown, GamePadButton::DPadDown),
    (DPadLeft, GamePadButton::DPadLeft),
    (DPadRight, GamePadButton::DPadRight),
    (Action1, GamePadButton::A),
    (Action2, GamePadButton::B),
    (Action3, GamePadButton::X),
    (Action4, GamePadButton::Y),
    (LeftBumper, GamePadButton::LeftShoulder),
    (RightBumper, GamePadButton::RightShoulder),
    (LeftStickButton, GamePadButton::LeftStick),
    (RightStickButton, GamePadButton::RightStick),
    (Start, GamePadButton::Start),
    (Back, GamePadButton::Back),
];

#[derive(Clone, Debug)]
pub struct XInputDevice {
    pub device: InputDevice,
    pub device_index: usize,
    state: GamePadState,
}

impl XInputDevice {
    pub(crate) fn new(device_index: usize) -> Self {
        let mut device = InputDevice::new(DeviceId(device_index as u32), "XInput Controller");
        device.sort_order = device_index as i32;
        device.meta = format!("XInput Device #{device_index}");
        device.device_class = InputDeviceClass::Controller;
        device.device_style = InputDeviceStyle::XboxOne;
        for (target, handle) in ANALOGS {
            device.add_analog(target, handle, DEAD_ZONES);
        }
        for (target, handle) in BUTTONS {
            device.add_control(target, handle);
        }
        Self { device, device_index, state: GamePadState::default() }
    }

    pub fn is_connected(&self) -> bool {
        self.state.is_connected
    }

    pub(crate) fn get_state(&mut self, input: &impl Input) {
        self.state = input.game_pad_state(self.device_index);
    }

    pub fn vibrate(&self, left_motor: f32, right_motor: f32, input: &impl Input) {
        input.set_vibration(self.device_index, left_motor, right_motor);
    }

    pub(crate) fn update(&mut self, input: &impl Input, tick: Tick) {
        self.get_state(input);
        let Self { device, state, .. } = self;
        device.update_left_stick_with_value(state.left_stick, tick);
        device.update_right_stick_with_value(state.right_stick, tick);
        device.update_with_value(LeftTrigger, state.left_trigger, tick);
        device.update_with_value(RightTrigger, state.right_trigger, tick);
        for (target, button) in PRESSED_BY {
            device.update_with_state(target, state.is_pressed(button), tick);
        }
        device.commit(tick);
    }
}
