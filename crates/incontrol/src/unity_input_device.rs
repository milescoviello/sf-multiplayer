use crate::utility::{apply_snapping, is_zero, mathf_max, mathf_min, target_is_alias};
use crate::{
    DeviceId, Input, InputControlType, InputDevice, InputRange, Tick, UnityInputDeviceProfile, UnknownDeviceControl,
};

const UNKNOWN_CONTROLS: usize = 20;

fn unknown_buttons() -> impl Iterator<Item = (usize, InputControlType)> {
    InputControlType::numbered(InputControlType::Button0, UNKNOWN_CONTROLS).enumerate()
}

fn unknown_analogs() -> impl Iterator<Item = (usize, InputControlType)> {
    InputControlType::numbered(InputControlType::Analog0, UNKNOWN_CONTROLS).enumerate()
}

#[derive(Clone, Copy, Debug, Default)]
struct AnalogSnapshotEntry {
    value: f32,
    max_value: f32,
    min_value: f32,
}

#[derive(Clone, Debug)]
pub struct UnityInputDevice {
    pub device: InputDevice,
    analog_snapshot: Option<[AnalogSnapshotEntry; UNKNOWN_CONTROLS]>,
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
        Self { device, analog_snapshot: None, profile, joystick_id }
    }

    pub(crate) fn update(&mut self, input: &impl Input, tick: Tick) {
        let Some(profile) = &self.profile else {
            for (button, target) in unknown_buttons() {
                self.device.update_with_state(target, self.read_raw_button_state(input, button), tick);
            }
            for (analog, target) in unknown_analogs() {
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

    pub(crate) fn take_snapshot(&mut self, input: &impl Input) {
        let mut snapshot = self.analog_snapshot.unwrap_or_default();
        for (analog, entry) in snapshot.iter_mut().enumerate() {
            entry.value = apply_snapping(self.read_raw_analog_value(input, analog), 0.5);
        }
        self.analog_snapshot = Some(snapshot);
    }

    pub(crate) fn get_first_pressed_analog(&mut self, input: &impl Input) -> Option<UnknownDeviceControl> {
        let mut snapshot = self.analog_snapshot?;
        let pressed = snapshot.iter_mut().zip(unknown_analogs()).find_map(|(entry, (analog, control))| {
            let source_range = entry.track(apply_snapping(self.read_raw_analog_value(input, analog), 0.5))?;
            Some(UnknownDeviceControl { control, source_range })
        });
        self.analog_snapshot = Some(snapshot);
        pressed
    }

    pub(crate) fn get_first_pressed_button(&self, input: &impl Input) -> Option<UnknownDeviceControl> {
        let mut buttons = unknown_buttons();
        let (_, control) = buttons.find(|(button, _)| self.read_raw_button_state(input, *button))?;
        Some(UnknownDeviceControl { control, source_range: InputRange::ZERO_TO_ONE })
    }
}

impl AnalogSnapshotEntry {
    fn track(&mut self, value: f32) -> Option<InputRange> {
        let mut moved = value - self.value;
        self.track_min_max_value(value);
        if moved > 0.1 {
            moved = self.max_value - self.value;
        }
        if moved < -0.1 {
            moved = self.min_value - self.value;
        }
        if moved > 1.9 {
            Some(InputRange::MINUS_ONE_TO_ONE)
        } else if moved < -0.9 {
            Some(InputRange::ZERO_TO_MINUS_ONE)
        } else {
            (moved > 0.9).then_some(InputRange::ZERO_TO_ONE)
        }
    }

    fn track_min_max_value(&mut self, current_value: f32) {
        self.max_value = mathf_max(self.max_value, current_value);
        self.min_value = mathf_min(self.min_value, current_value);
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
    for (button, target) in unknown_buttons() {
        device.add_control(target, format!("Button {button}"));
    }
    for (analog, target) in unknown_analogs() {
        device.add_analog(target, format!("Analog {analog}"), [0.2, 0.9]);
    }
}
