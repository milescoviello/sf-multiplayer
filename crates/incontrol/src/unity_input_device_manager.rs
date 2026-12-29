use crate::profiles::UNITY_PROFILES;
use crate::{Platform, UnityInputDeviceProfile};

#[derive(Clone, Debug)]
pub struct UnityInputDeviceManager {
    system_device_profiles: Vec<(&'static str, UnityInputDeviceProfile)>,
}

impl UnityInputDeviceManager {
    pub fn new(platform: &Platform) -> Self {
        let mut manager = Self { system_device_profiles: vec![] };
        manager.add_system_device_profiles(platform);
        manager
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
}
