use crate::{InputControlMapping, InputDeviceClass, InputDeviceStyle, Platform};

#[derive(Clone, Debug, PartialEq)]
pub struct InputDeviceProfile {
    pub name: Option<&'static str>,
    pub meta: Option<&'static str>,
    pub analog_mappings: Vec<InputControlMapping>,
    pub button_mappings: Vec<InputControlMapping>,
    pub include_platforms: &'static [&'static str],
    pub exclude_platforms: &'static [&'static str],
    pub max_system_build_number: i32,
    pub min_system_build_number: i32,
    pub device_class: InputDeviceClass,
    pub device_style: InputDeviceStyle,
    pub sensitivity: f32,
    pub lower_dead_zone: f32,
    pub upper_dead_zone: f32,
}

impl Default for InputDeviceProfile {
    fn default() -> Self {
        Self {
            name: Some(""),
            meta: Some(""),
            analog_mappings: vec![],
            button_mappings: vec![],
            include_platforms: &[],
            exclude_platforms: &[],
            max_system_build_number: 0,
            min_system_build_number: 0,
            device_class: InputDeviceClass::Unknown,
            device_style: InputDeviceStyle::Unknown,
            sensitivity: 1.0,
            lower_dead_zone: 0.0,
            upper_dead_zone: 1.0,
        }
    }
}

impl InputDeviceProfile {
    pub(crate) fn of_a_joystick() -> Self {
        Self { sensitivity: 1.0, lower_dead_zone: 0.2, upper_dead_zone: 0.9, ..Self::default() }
    }

    pub fn is_supported_on_this_platform(&self, platform: &Platform) -> bool {
        let build = platform.system_build_number;
        if self.max_system_build_number > 0 && build > self.max_system_build_number
            || self.min_system_build_number > 0 && build < self.min_system_build_number
            || self.exclude_platforms.iter().any(|name| platform.is(name))
        {
            return false;
        }
        self.include_platforms.is_empty() || self.include_platforms.iter().any(|name| platform.is(name))
    }

    pub fn analog_count(&self) -> usize {
        self.analog_mappings.len()
    }

    pub fn button_count(&self) -> usize {
        self.button_mappings.len()
    }
}
