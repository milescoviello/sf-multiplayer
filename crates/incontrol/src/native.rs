use crate::NativeDeviceInfo;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NativeInputOptions {
    pub update_rate: u16,
    pub enable_x_input: bool,
    pub prevent_sleep: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NativeVersionInfo {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub build: u32,
}

pub trait Native {
    fn init(&self, options: NativeInputOptions);
    fn stop(&self);
    fn get_version_info(&self) -> NativeVersionInfo;
    fn get_device_info(&self, handle: u32) -> Option<NativeDeviceInfo>;
    fn get_device_state(&self, handle: u32) -> Option<Vec<i16>>;
    fn get_device_events(&self) -> Vec<u32>;
    fn set_haptic_state(&self, handle: u32, motors: [u8; 2]);
    fn set_light_color(&self, handle: u32, color: [u8; 3]);
    fn set_light_flash(&self, handle: u32, durations: [u8; 2]);
}
