use crate::pattern::is_match;
use crate::{InputDeviceProfile, Platform, VersionInfo};

#[derive(Clone, Debug, PartialEq)]
pub struct UnityInputDeviceProfile {
    pub profile: InputDeviceProfile,
    pub joystick_names: &'static [&'static str],
    pub joystick_regex: &'static [&'static str],
    pub last_resort_regex: Option<&'static str>,
    pub min_unity_version: VersionInfo,
    pub max_unity_version: VersionInfo,
}

impl UnityInputDeviceProfile {
    pub(crate) fn new() -> Self {
        Self {
            profile: InputDeviceProfile::of_a_joystick(),
            joystick_names: &[],
            joystick_regex: &[],
            last_resort_regex: None,
            min_unity_version: VersionInfo::new(3, 0, 0, 0),
            max_unity_version: VersionInfo::new(9, 0, 0, 0),
        }
    }

    pub fn is_joystick(&self) -> bool {
        self.last_resort_regex.is_some() || !self.joystick_names.is_empty() || !self.joystick_regex.is_empty()
    }

    pub fn is_not_joystick(&self) -> bool {
        !self.is_joystick()
    }

    pub fn is_supported_on_this_platform(&self, platform: &Platform) -> bool {
        self.is_supported_on_this_version_of_unity() && self.profile.is_supported_on_this_platform(platform)
    }

    fn is_supported_on_this_version_of_unity(&self) -> bool {
        (self.min_unity_version..=self.max_unity_version).contains(&VersionInfo::unity_version())
    }

    pub fn has_joystick_name(&self, joystick_name: &str) -> bool {
        self.is_joystick()
            && (self.joystick_names.iter().any(|name| name.eq_ignore_ascii_case(joystick_name))
                || self.joystick_regex.iter().any(|pattern| is_match(joystick_name, pattern)))
    }

    pub fn has_last_resort_regex(&self, joystick_name: &str) -> bool {
        self.last_resort_regex.is_some_and(|pattern| is_match(joystick_name, pattern))
    }

    pub fn has_joystick_or_regex_name(&self, joystick_name: &str) -> bool {
        self.has_joystick_name(joystick_name) || self.has_last_resort_regex(joystick_name)
    }
}
