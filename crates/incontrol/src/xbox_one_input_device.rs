use crate::InputControlType::{
    Action1, Action2, Action3, Action4, LeftBumper, LeftStickButton, Menu, RightBumper, RightStickButton, View,
};
use crate::x_input_device::{ANALOGS, DEAD_ZONES};
use crate::{DeviceId, InputControlType, InputDevice, InputDeviceClass, InputDeviceStyle};

const ANALOG_IDS: [usize; 6] = [0, 1, 3, 4, 8, 9];
const BUTTONS: [(InputControlType, &str); 10] = [
    (Action1, "A"),
    (Action2, "B"),
    (Action3, "X"),
    (Action4, "Y"),
    (LeftBumper, "Left Bumper"),
    (RightBumper, "Right Bumper"),
    (LeftStickButton, "Left Stick Button"),
    (RightStickButton, "Right Stick Button"),
    (View, "View"),
    (Menu, "Menu"),
];

#[derive(Clone, Debug)]
pub struct XboxOneInputDevice {
    pub device: InputDevice,
    joystick_id: u32,
    analog_axis_name_for_id: [Option<String>; 16],
}

impl XboxOneInputDevice {
    pub fn new(joystick_id: u32) -> Self {
        let mut device = InputDevice::new(DeviceId(joystick_id), "Xbox One Controller");
        device.sort_order = joystick_id.cast_signed();
        device.meta = format!("Xbox One Device #{joystick_id}");
        device.device_class = InputDeviceClass::Controller;
        device.device_style = InputDeviceStyle::XboxOne;
        for (target, handle) in ANALOGS {
            device.add_analog(target, handle, DEAD_ZONES);
        }
        for (target, handle) in BUTTONS {
            device.add_control(target, handle);
        }
        let mut own = Self { device, joystick_id, analog_axis_name_for_id: Default::default() };
        own.cache_analog_axis_names();
        own
    }

    pub fn joystick_id(&self) -> u32 {
        self.joystick_id
    }

    pub const fn is_connected() -> bool {
        false
    }

    pub fn analog_axis_name_for_id(&self, analog_id: usize) -> Option<&str> {
        self.analog_axis_name_for_id[analog_id].as_deref()
    }

    fn cache_analog_axis_name_for_id(&mut self, analog_id: usize) {
        let name = format!("joystick {} analog {analog_id}", self.joystick_id);
        self.analog_axis_name_for_id[analog_id] = Some(name);
    }

    fn cache_analog_axis_names(&mut self) {
        for analog_id in ANALOG_IDS {
            self.cache_analog_axis_name_for_id(analog_id);
        }
    }
}
