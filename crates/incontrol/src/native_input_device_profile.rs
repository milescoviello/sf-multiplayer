use crate::{InputDeviceProfile, NativeDeviceInfo, NativeInputDeviceMatcher};

#[derive(Clone, Debug, PartialEq)]
pub struct NativeInputDeviceProfile {
    pub profile: InputDeviceProfile,
    pub matchers: Vec<NativeInputDeviceMatcher>,
    pub last_resort_matchers: Vec<NativeInputDeviceMatcher>,
}

impl NativeInputDeviceProfile {
    pub(crate) fn new() -> Self {
        Self { profile: InputDeviceProfile::of_a_joystick(), matchers: vec![], last_resort_matchers: vec![] }
    }

    pub(crate) fn known_as(
        self,
        name: &'static str,
        meta: &'static str,
        matchers: Vec<NativeInputDeviceMatcher>,
    ) -> Self {
        let profile = InputDeviceProfile { name: Some(name), meta: Some(meta), ..self.profile };
        Self { profile, matchers, ..self }
    }

    pub fn matches(&self, device_info: &NativeDeviceInfo) -> bool {
        self.matchers.iter().any(|matcher| matcher.matches(device_info))
    }

    /// The library asks the first list again here, so its matchers of last resort never count.
    pub fn last_resort_matches(&self, device_info: &NativeDeviceInfo) -> bool {
        self.matches(device_info)
    }
}
