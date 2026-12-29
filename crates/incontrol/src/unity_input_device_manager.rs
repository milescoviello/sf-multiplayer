use crate::profiles::UNITY_PROFILES;
use crate::{AttachedDevices, DeviceId, Input, Platform, UnityInputDevice, UnityInputDeviceProfile};

const DEVICE_REFRESH_INTERVAL: f32 = 1.0;
const AFTER_THE_X_INPUT_DEVICES: u32 = 4;

#[derive(Clone, Debug)]
pub struct UnityInputDeviceManager {
    system_device_profiles: Vec<(&'static str, UnityInputDeviceProfile)>,
    hidden_profiles: &'static [&'static str],
    ignores_nameless_joysticks: bool,
    pub(crate) devices: Vec<UnityInputDevice>,
    pub(crate) detached_devices: Vec<UnityInputDevice>,
    device_refresh_timer: f32,
    joystick_names: Vec<String>,
    next_id: u32,
}

impl UnityInputDeviceManager {
    pub fn new(platform: &Platform) -> Self {
        let mut manager = Self {
            system_device_profiles: vec![],
            hidden_profiles: &[],
            ignores_nameless_joysticks: platform.is("Windows"),
            devices: vec![],
            detached_devices: vec![],
            device_refresh_timer: 0.0,
            joystick_names: vec![],
            next_id: AFTER_THE_X_INPUT_DEVICES,
        };
        manager.add_system_device_profiles(platform);
        manager
    }

    pub(crate) fn hide_devices_with_profiles(&mut self, profiles: &'static [&'static str]) {
        self.hidden_profiles = profiles;
    }

    fn add_system_device_profiles(&mut self, platform: &Platform) {
        let profiles = UNITY_PROFILES.iter().map(|(name, make)| (*name, make()));
        self.system_device_profiles =
            profiles.filter(|(_, profile)| profile.is_supported_on_this_platform(platform)).collect();
    }

    pub fn system_device_profiles(&self) -> &[(&'static str, UnityInputDeviceProfile)] {
        &self.system_device_profiles
    }

    pub fn profile_for(&self, unity_joystick_name: &str) -> Option<&(&'static str, UnityInputDeviceProfile)> {
        let mut profiles = self.system_device_profiles.iter();
        profiles
            .clone()
            .find(|(_, profile)| profile.has_joystick_name(unity_joystick_name))
            .or_else(|| profiles.find(|(_, profile)| profile.has_last_resort_regex(unity_joystick_name)))
    }

    pub(crate) fn update(&mut self, input: &impl Input, delta_time: f32, attached: &mut AttachedDevices) {
        self.device_refresh_timer += delta_time;
        if self.device_refresh_timer >= DEVICE_REFRESH_INTERVAL {
            self.device_refresh_timer = 0.0;
            if self.joystick_names != input.joystick_names() {
                self.reload_devices(input, attached);
            }
        }
    }

    pub(crate) fn reload_devices(&mut self, input: &impl Input, attached: &mut AttachedDevices) {
        self.joystick_names = input.joystick_names();
        self.detach_devices(attached);
        self.attach_keyboard_devices(attached);
        self.attach_joystick_devices(attached);
    }

    fn detach_devices(&mut self, attached: &mut AttachedDevices) {
        for own in &mut self.devices {
            attached.detach_device(&mut own.device);
        }
        self.detached_devices.append(&mut self.devices);
    }

    fn attach_device(
        &mut self,
        profile: Option<UnityInputDeviceProfile>,
        joystick_id: usize,
        joystick_name: &str,
        attached: &mut AttachedDevices,
    ) {
        let mut own = UnityInputDevice::new(DeviceId(self.next_id), profile, joystick_id, joystick_name);
        self.next_id += 1;
        attached.attach_device(&mut own.device);
        self.devices.push(own);
    }

    fn attach_keyboard_devices(&mut self, attached: &mut AttachedDevices) {
        let profiles = self.system_device_profiles.iter().filter(|(_, profile)| profile.is_not_joystick());
        for profile in profiles.map(|(_, profile)| profile.clone()).collect::<Vec<_>>() {
            self.attach_device(Some(profile), 0, "", attached);
        }
    }

    fn attach_joystick_devices(&mut self, attached: &mut AttachedDevices) {
        for (place, name) in self.joystick_names.clone().iter().enumerate() {
            self.detect_joystick_device(place + 1, name, attached);
        }
    }

    fn detect_joystick_device(&mut self, joystick_id: usize, joystick_name: &str, attached: &mut AttachedDevices) {
        if joystick_name.to_ascii_lowercase().contains("webcam")
            || self.ignores_nameless_joysticks && joystick_name.is_empty()
        {
            return;
        }
        let found = self.profile_for(joystick_name);
        if found.is_none_or(|(name, _)| !self.hidden_profiles.contains(name)) {
            let profile = found.map(|(_, profile)| profile.clone());
            self.attach_device(profile, joystick_id, joystick_name, attached);
        }
    }
}
