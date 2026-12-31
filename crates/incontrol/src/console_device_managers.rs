use crate::{AttachedDevices, InputDevice, OuyaEverywhereDevice, Platform, XboxOneInputDevice};

fn follow(device: &mut InputDevice, was_connected: &mut bool, is_connected: bool, attached: &mut AttachedDevices) {
    if is_connected == *was_connected {
        return;
    }
    if is_connected {
        attached.attach_device(device);
    } else {
        attached.detach_device(device);
    }
    *was_connected = is_connected;
}

#[derive(Clone, Debug)]
pub struct OuyaEverywhereDeviceManager {
    pub devices: [OuyaEverywhereDevice; 4],
    device_connected: [bool; 4],
}

impl Default for OuyaEverywhereDeviceManager {
    fn default() -> Self {
        Self { devices: [0, 1, 2, 3].map(OuyaEverywhereDevice::new), device_connected: [false; 4] }
    }
}

impl OuyaEverywhereDeviceManager {
    pub fn update(&mut self, attached: &mut AttachedDevices) {
        for (own, connected) in self.devices.iter_mut().zip(&mut self.device_connected) {
            follow(&mut own.device, connected, OuyaEverywhereDevice::is_connected(), attached);
        }
    }
}

#[derive(Clone, Debug)]
pub struct XboxOneInputDeviceManager {
    pub devices: [XboxOneInputDevice; 8],
    device_connected: [bool; 8],
}

impl XboxOneInputDeviceManager {
    fn new(attached: &mut AttachedDevices) -> Self {
        let devices = [1, 2, 3, 4, 5, 6, 7, 8].map(XboxOneInputDevice::new);
        let mut own = Self { devices, device_connected: [false; 8] };
        own.update(attached);
        own
    }

    pub fn update(&mut self, attached: &mut AttachedDevices) {
        for (own, connected) in self.devices.iter_mut().zip(&mut self.device_connected) {
            follow(&mut own.device, connected, XboxOneInputDevice::is_connected(), attached);
        }
    }

    pub fn check_platform_support(platform: &Platform) -> bool {
        platform.is("Xbox One")
    }

    pub fn enable(platform: &Platform, attached: &mut AttachedDevices) -> Option<Self> {
        Self::check_platform_support(platform).then(|| Self::new(attached))
    }
}
