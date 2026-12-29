use crate::{AttachedDevices, Input, XInputDevice};

pub(crate) const HIDDEN_PROFILES: [&str; 7] = [
    "InControl.Xbox360WinProfile",
    "InControl.XboxOneWinProfile",
    "InControl.XboxOneWin10Profile",
    "InControl.XboxOneWin10AEProfile",
    "InControl.LogitechF310ModeXWinProfile",
    "InControl.LogitechF510ModeXWinProfile",
    "InControl.LogitechF710ModeXWinProfile",
];

#[derive(Clone, Debug)]
pub struct XInputDeviceManager {
    pub(crate) devices: [XInputDevice; 4],
    device_connected: [bool; 4],
}

impl XInputDeviceManager {
    pub(crate) fn new() -> Self {
        Self { devices: std::array::from_fn(XInputDevice::new), device_connected: [false; 4] }
    }

    pub(crate) fn update(&mut self, input: &impl Input, attached: &mut AttachedDevices) {
        for (own, connected) in self.devices.iter_mut().zip(&mut self.device_connected) {
            if !own.is_connected() {
                own.get_state(input);
            }
            if own.is_connected() != *connected {
                *connected = own.is_connected();
                if *connected {
                    attached.attach_device(&mut own.device);
                } else {
                    attached.detach_device(&mut own.device);
                    input.set_vibration(own.device_index, 0.0, 0.0);
                }
            }
        }
    }
}
