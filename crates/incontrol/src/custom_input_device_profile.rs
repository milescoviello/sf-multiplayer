use crate::{InputControlSource, InputDeviceProfile, KeyCode, UnityInputDeviceProfile};

pub const MOUSE_BUTTON0: InputControlSource = InputControlSource::UnityMouseButton(0);
pub const MOUSE_BUTTON1: InputControlSource = InputControlSource::UnityMouseButton(1);
pub const MOUSE_BUTTON2: InputControlSource = InputControlSource::UnityMouseButton(2);
pub const MOUSE_X_AXIS: InputControlSource = InputControlSource::UnityMouseAxis("mouse x");
pub const MOUSE_Y_AXIS: InputControlSource = InputControlSource::UnityMouseAxis("mouse y");
pub const MOUSE_SCROLL_WHEEL: InputControlSource = InputControlSource::UnityMouseAxis("mouse z");

pub fn custom_input_device_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Custom Device Profile"),
            meta: Some("Custom Device Profile"),
            include_platforms: &["Windows", "Mac", "Linux"],
            ..InputDeviceProfile::default()
        },
        ..UnityInputDeviceProfile::new()
    }
}

pub fn key_code_button(key_code_list: &'static [KeyCode]) -> InputControlSource {
    InputControlSource::UnityKeyCode(key_code_list)
}

pub fn key_code_combo_button(key_code_list: &'static [KeyCode]) -> InputControlSource {
    InputControlSource::UnityKeyCodeCombo(key_code_list)
}
