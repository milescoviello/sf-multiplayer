use crate::profiles::NATIVE_PROFILES;
use crate::{NativeDeviceInfo, NativeInputDeviceProfile, Platform};

#[derive(Clone, Debug)]
pub struct NativeInputDeviceManager {
    system_device_profiles: Vec<(&'static str, NativeInputDeviceProfile)>,
}

impl NativeInputDeviceManager {
    pub fn new(platform: &Platform) -> Self {
        let mut manager = Self { system_device_profiles: vec![] };
        manager.add_system_device_profiles(platform);
        manager
    }

    fn add_system_device_profiles(&mut self, platform: &Platform) {
        let profiles = NATIVE_PROFILES.iter().map(|(name, make)| (*name, make()));
        self.system_device_profiles =
            profiles.filter(|(_, profile)| profile.profile.is_supported_on_this_platform(platform)).collect();
    }

    pub fn system_device_profiles(&self) -> &[(&'static str, NativeInputDeviceProfile)] {
        &self.system_device_profiles
    }

    pub fn profile_for(&self, device_info: &NativeDeviceInfo) -> Option<&(&'static str, NativeInputDeviceProfile)> {
        let mut profiles = self.system_device_profiles.iter();
        profiles
            .clone()
            .find(|(_, profile)| profile.matches(device_info))
            .or_else(|| profiles.find(|(_, profile)| profile.last_resort_matches(device_info)))
    }
}
