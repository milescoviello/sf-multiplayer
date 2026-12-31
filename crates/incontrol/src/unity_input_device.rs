use crate::analog_snapshot::{AnalogSnapshot, RawControls, get_first_pressed_button};
use crate::utility::{is_zero, mathf_max, mathf_min, target_is_alias};
use crate::{
    DeviceId, Input, InputControlMapping, InputControlType, InputDevice, InputDeviceProfile, InputError, Tick,
    UnityInputDeviceProfile, UnknownDeviceControl,
};

const UNKNOWN_CONTROLS: usize = 20;

fn unknown_buttons() -> impl Iterator<Item = (usize, InputControlType)> {
    InputControlType::numbered(InputControlType::Button0, UNKNOWN_CONTROLS).enumerate()
}

fn unknown_analogs() -> impl Iterator<Item = (usize, InputControlType)> {
    InputControlType::numbered(InputControlType::Analog0, UNKNOWN_CONTROLS).enumerate()
}

struct Joystick<'a, I> {
    input: &'a I,
    id: usize,
}

impl<I: Input> RawControls for Joystick<'_, I> {
    fn num_unknown_buttons(&self) -> usize {
        UNKNOWN_CONTROLS
    }

    fn num_unknown_analogs(&self) -> usize {
        UNKNOWN_CONTROLS
    }

    fn read_raw_button_state(&self, index: usize) -> bool {
        self.input.joystick_button(self.id, index)
    }

    fn read_raw_analog_value(&self, index: usize) -> f32 {
        self.input.joystick_analog(self.id, index)
    }
}

#[derive(Clone, Debug)]
pub struct UnityInputDevice {
    pub device: InputDevice,
    analog_snapshot: AnalogSnapshot,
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
            Some(profile) => add_the_controls_of(&profile.profile, &mut device),
            None => add_unknown_controls(&mut device, joystick_name),
        }
        Self { device, analog_snapshot: AnalogSnapshot::default(), profile, joystick_id }
    }

    pub(crate) fn update(&mut self, input: &impl Input, tick: Tick) -> Result<(), InputError> {
        let joystick = Joystick { input, id: self.joystick_id };
        self.device.has_to_be_committed(tick)?;
        let Some(profile) = &self.profile else {
            for (button, target) in unknown_buttons() {
                self.device.update_with_state(target, joystick.read_raw_button_state(button), tick);
            }
            for (analog, target) in unknown_analogs() {
                self.device.update_with_value(target, joystick.read_raw_analog_value(analog), tick);
            }
            return Ok(());
        };
        let is_of_a_joystick = |mapping: &InputControlMapping| mapping.source.is_of_a_joystick();
        let InputDeviceProfile { analog_mappings, button_mappings, .. } = &profile.profile;
        if self.joystick_id == 0 && analog_mappings.iter().chain(button_mappings).any(is_of_a_joystick) {
            return Err(InputError::IndexOutOfRange);
        }
        for mapping in &profile.profile.analog_mappings {
            let value = mapping.source.get_value(input, &joystick);
            let Some(control) = self.device.control_mut(mapping.target) else { continue };
            if !mapping.ignore_initial_zero_value || !control.is_on_zero_tick() || !is_zero(value) {
                control.update_with_value(mapping.map_value(value), tick);
            }
        }
        for mapping in &profile.profile.button_mappings {
            self.device.update_with_state(mapping.target, mapping.source.get_state(input, &joystick), tick);
        }
        Ok(())
    }

    pub(crate) fn take_snapshot(&mut self, input: &impl Input) {
        self.analog_snapshot.take_snapshot(&Joystick { input, id: self.joystick_id });
    }

    pub(crate) fn get_first_pressed(&mut self, input: &impl Input) -> Option<UnknownDeviceControl> {
        let joystick = Joystick { input, id: self.joystick_id };
        get_first_pressed_button(&joystick).or_else(|| self.analog_snapshot.get_first_pressed_analog(&joystick))
    }
}

pub(crate) fn add_the_controls_of(profile: &InputDeviceProfile, device: &mut InputDevice) {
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
    for (button, target) in unknown_buttons() {
        device.add_control(target, format!("Button {button}"));
    }
    for (analog, target) in unknown_analogs() {
        device.add_analog(target, format!("Analog {analog}"), [0.2, 0.9]);
    }
}
