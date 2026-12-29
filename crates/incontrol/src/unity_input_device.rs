use crate::utility::{is_zero, mathf_max, mathf_min, target_is_alias};
use crate::{DeviceId, Input, InputControlType, InputDevice, Tick, UnityInputDeviceProfile};

const UNKNOWN_BUTTONS: [InputControlType; 20] = [
    InputControlType::Button0,
    InputControlType::Button1,
    InputControlType::Button2,
    InputControlType::Button3,
    InputControlType::Button4,
    InputControlType::Button5,
    InputControlType::Button6,
    InputControlType::Button7,
    InputControlType::Button8,
    InputControlType::Button9,
    InputControlType::Button10,
    InputControlType::Button11,
    InputControlType::Button12,
    InputControlType::Button13,
    InputControlType::Button14,
    InputControlType::Button15,
    InputControlType::Button16,
    InputControlType::Button17,
    InputControlType::Button18,
    InputControlType::Button19,
];
const UNKNOWN_ANALOGS: [InputControlType; 20] = [
    InputControlType::Analog0,
    InputControlType::Analog1,
    InputControlType::Analog2,
    InputControlType::Analog3,
    InputControlType::Analog4,
    InputControlType::Analog5,
    InputControlType::Analog6,
    InputControlType::Analog7,
    InputControlType::Analog8,
    InputControlType::Analog9,
    InputControlType::Analog10,
    InputControlType::Analog11,
    InputControlType::Analog12,
    InputControlType::Analog13,
    InputControlType::Analog14,
    InputControlType::Analog15,
    InputControlType::Analog16,
    InputControlType::Analog17,
    InputControlType::Analog18,
    InputControlType::Analog19,
];

#[derive(Clone, Debug)]
pub struct UnityInputDevice {
    pub device: InputDevice,
    profile: Option<UnityInputDeviceProfile>,
    pub joystick_id: usize,
}

impl UnityInputDevice {
    pub(crate) fn new(
        id: DeviceId,
        profile: Option<UnityInputDeviceProfile>,
        joystick_id: usize,
        joystick_name: &str,
    ) -> Self {
        let mut device = InputDevice::new(id, "Unknown Device");
        if joystick_id != 0 {
            device.sort_order = 100 + joystick_id as i32;
        }
        match &profile {
            Some(profile) => add_the_controls_of(profile, &mut device),
            None => add_unknown_controls(&mut device, joystick_name),
        }
        Self { device, profile, joystick_id }
    }

    pub(crate) fn update(&mut self, input: &impl Input, tick: Tick) {
        let Some(profile) = &self.profile else {
            for (button, target) in UNKNOWN_BUTTONS.into_iter().enumerate() {
                self.device.update_with_state(target, self.read_raw_button_state(input, button), tick);
            }
            for (analog, target) in UNKNOWN_ANALOGS.into_iter().enumerate() {
                self.device.update_with_value(target, self.read_raw_analog_value(input, analog), tick);
            }
            return;
        };
        for mapping in &profile.profile.analog_mappings {
            let value = mapping.source.get_value(input, self.joystick_id);
            let Some(control) = self.device.control_mut(mapping.target) else { continue };
            if !mapping.ignore_initial_zero_value || !control.is_on_zero_tick() || !is_zero(value) {
                control.update_with_value(mapping.map_value(value), tick);
            }
        }
        for mapping in &profile.profile.button_mappings {
            self.device.update_with_state(mapping.target, mapping.source.get_state(input, self.joystick_id), tick);
        }
    }

    pub(crate) fn read_raw_button_state(&self, input: &impl Input, index: usize) -> bool {
        input.joystick_button(self.joystick_id, index)
    }

    pub(crate) fn read_raw_analog_value(&self, input: &impl Input, index: usize) -> f32 {
        input.joystick_analog(self.joystick_id, index)
    }
}

fn add_the_controls_of(own: &UnityInputDeviceProfile, device: &mut InputDevice) {
    let profile = &own.profile;
    profile.name.unwrap_or_default().clone_into(&mut device.name);
    profile.meta.unwrap_or_default().clone_into(&mut device.meta);
    device.device_class = profile.device_class;
    device.device_style = profile.device_style;
    for mapping in profile.analog_mappings.iter().filter(|mapping| !target_is_alias(mapping.target)) {
        let control = device.add_control(mapping.target, mapping.handle);
        control.set_sensitivity(mathf_min(profile.sensitivity, mapping.sensitivity));
        control.set_lower_dead_zone(mathf_max(profile.lower_dead_zone, mapping.lower_dead_zone));
        control.set_upper_dead_zone(mathf_min(profile.upper_dead_zone, mapping.upper_dead_zone));
        control.raw = mapping.raw;
        control.passive = mapping.passive;
    }
    for mapping in profile.button_mappings.iter().filter(|mapping| !target_is_alias(mapping.target)) {
        device.add_control(mapping.target, mapping.handle).passive = mapping.passive;
    }
}

fn add_unknown_controls(device: &mut InputDevice, joystick_name: &str) {
    device.is_known = false;
    device.meta = format!("\"{joystick_name}\"");
    for (button, target) in UNKNOWN_BUTTONS.into_iter().enumerate() {
        device.add_control(target, format!("Button {button}"));
    }
    for (analog, target) in UNKNOWN_ANALOGS.into_iter().enumerate() {
        device.add_analog(target, format!("Analog {analog}"), [0.2, 0.9]);
    }
}
