use crate::InputControlType::{
    Action1, Action2, Action3, Action4, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftTrigger, Menu, RightBumper, RightStickButton, RightTrigger,
};
use crate::x_input_device::ANALOGS;
use crate::{DeviceId, InputControlType, InputDevice};

const STICKS: usize = 8;
const REST: [(InputControlType, &str); 15] = [
    (LeftTrigger, "Left Trigger"),
    (RightTrigger, "Right Trigger"),
    (DPadUp, "DPad Up"),
    (DPadDown, "DPad Down"),
    (DPadLeft, "DPad Left"),
    (DPadRight, "DPad Right"),
    (Action1, "O"),
    (Action2, "A"),
    (Action3, "Y"),
    (Action4, "U"),
    (LeftBumper, "Left Bumper"),
    (RightBumper, "Right Bumper"),
    (LeftStickButton, "Left Stick Button"),
    (RightStickButton, "Right Stick Button"),
    (Menu, "Menu"),
];

#[derive(Clone, Debug)]
pub struct OuyaEverywhereDevice {
    pub device: InputDevice,
    device_index: u32,
}

impl OuyaEverywhereDevice {
    pub fn new(device_index: u32) -> Self {
        let mut device = InputDevice::new(DeviceId(device_index), "OUYA Controller");
        device.sort_order = device_index.cast_signed();
        device.meta = format!("OUYA Everywhere Device #{device_index}");
        for (target, handle) in ANALOGS.into_iter().take(STICKS).chain(REST) {
            device.add_control(target, handle);
        }
        Self { device, device_index }
    }

    pub fn device_index(&self) -> u32 {
        self.device_index
    }

    pub const fn is_connected() -> bool {
        false
    }
}
