use crate::analog_snapshot::{AnalogSnapshot, RawControls, get_first_pressed_button};
use crate::unity_input_device::add_the_controls_of;
use crate::utility::{clamp01, is_zero};
use crate::{
    DeviceId, Input, InputControlType, InputDevice, InputError, Native, NativeDeviceInfo, NativeInputDeviceProfile,
    Tick, UnknownDeviceControl,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct NativeState {
    buttons: Vec<i16>,
    analogs: Vec<i16>,
}

impl RawControls for NativeState {
    fn num_unknown_buttons(&self) -> usize {
        self.buttons.len()
    }

    fn num_unknown_analogs(&self) -> usize {
        self.analogs.len()
    }

    fn read_raw_button_state(&self, index: usize) -> bool {
        const LET_GO: i16 = -32767;
        self.buttons.get(index).is_some_and(|button| *button > LET_GO)
    }

    fn read_raw_analog_value(&self, index: usize) -> f32 {
        self.analogs.get(index).map_or(0.0, |analog| f32::from(*analog) / 32767.0)
    }
}

#[derive(Clone, Debug)]
pub struct NativeInputDevice {
    pub device: InputDevice,
    handle: u32,
    info: NativeDeviceInfo,
    state: NativeState,
    analog_snapshot: AnalogSnapshot,
    profile: Option<NativeInputDeviceProfile>,
    skip_update_frames: u32,
}

fn float_to_byte(value: f32) -> u8 {
    (f64::from(clamp01(value)) * 255.0) as u8
}

impl NativeInputDevice {
    pub(crate) fn new(id: DeviceId) -> Self {
        Self {
            device: InputDevice::new(id, ""),
            handle: 0,
            info: NativeDeviceInfo::default(),
            state: NativeState::default(),
            analog_snapshot: AnalogSnapshot::default(),
            profile: None,
            skip_update_frames: 0,
        }
    }

    pub fn handle(&self) -> u32 {
        self.handle
    }

    pub fn info(&self) -> &NativeDeviceInfo {
        &self.info
    }

    pub(crate) fn initialize(
        &mut self,
        device_handle: u32,
        device_info: NativeDeviceInfo,
        device_profile: Option<NativeInputDeviceProfile>,
    ) -> Result<(), InputError> {
        self.handle = device_handle;
        self.info = device_info;
        self.profile = device_profile;
        self.state = NativeState {
            buttons: vec![0; self.info.num_buttons as usize],
            analogs: vec![0; self.info.num_analogs as usize],
        };
        self.analog_snapshot = AnalogSnapshot::default();
        let device = &mut self.device;
        device.sort_order = 1000_i32.wrapping_add(device_handle.cast_signed());
        device.is_known = self.profile.is_some();
        device.clear_input_state();
        device.clear_controls();
        if let Some(profile) = &self.profile {
            add_the_controls_of(&profile.profile, device);
            for (own, text) in [(&mut device.name, profile.profile.name), (&mut device.meta, profile.profile.meta)] {
                text.unwrap_or(&self.info.name).clone_into(own);
            }
        } else {
            "Unknown Device".clone_into(&mut device.name);
            self.info.name.clone_into(&mut device.meta);
            for button in 0..self.info.num_buttons {
                let target = InputControlType::at(500 + button).ok_or(InputError::IndexOutOfRange)?;
                device.add_control(target, format!("Button {button}"));
            }
            for analog in 0..self.info.num_analogs {
                let target = InputControlType::at(400 + analog).ok_or(InputError::IndexOutOfRange)?;
                device.add_analog(target, format!("Analog {analog}"), [0.2, 0.9]);
            }
        }
        self.skip_update_frames = 1;
        Ok(())
    }

    pub fn initialize_again(&mut self, device_handle: u32, device_info: NativeDeviceInfo) -> Result<(), InputError> {
        let profile = self.profile.take();
        self.initialize(device_handle, device_info, profile)
    }

    fn read_state(&mut self, native: &dyn Native) {
        if let Some(state) = native.get_device_state(self.handle) {
            let mut state = state.into_iter();
            let NativeState { buttons, analogs } = &mut self.state;
            for (own, now) in buttons.iter_mut().chain(analogs).zip(&mut state) {
                *own = now;
            }
        }
    }

    pub(crate) fn update(&mut self, native: &dyn Native, input: &impl Input, tick: Tick) -> Result<(), InputError> {
        if self.skip_update_frames > 0 {
            self.skip_update_frames -= 1;
            return Ok(());
        }
        self.read_state(native);
        self.device.has_to_be_committed(tick)?;
        let Self { device, state, profile, .. } = self;
        let Some(profile) = profile else {
            for (button, target) in (500..).take(state.buttons.len()).enumerate() {
                if let Some(target) = InputControlType::at(target) {
                    device.update_with_state(target, state.read_raw_button_state(button), tick);
                }
            }
            for (analog, target) in (400..).take(state.analogs.len()).enumerate() {
                if let Some(target) = InputControlType::at(target) {
                    device.update_with_value(target, state.read_raw_analog_value(analog), tick);
                }
            }
            return Ok(());
        };
        for mapping in &profile.profile.analog_mappings {
            let value = mapping.source.get_value(input, state);
            let Some(control) = device.control_mut(mapping.target) else { continue };
            if !mapping.ignore_initial_zero_value || !control.is_on_zero_tick() || !is_zero(value) {
                control.update_with_value(mapping.map_value(value), tick);
            }
        }
        for mapping in &profile.profile.button_mappings {
            device.update_with_state(mapping.target, mapping.source.get_state(input, state), tick);
        }
        Ok(())
    }

    pub(crate) fn take_snapshot(&mut self) {
        self.analog_snapshot.take_snapshot(&self.state);
    }

    pub(crate) fn get_first_pressed(&mut self) -> Option<UnknownDeviceControl> {
        get_first_pressed_button(&self.state).or_else(|| self.analog_snapshot.get_first_pressed_analog(&self.state))
    }

    pub fn vibrate(&self, left_motor: f32, right_motor: f32, native: &dyn Native) {
        native.set_haptic_state(self.handle, [left_motor, right_motor].map(float_to_byte));
    }

    pub fn set_light_color(&self, color: [f32; 3], native: &dyn Native) {
        native.set_light_color(self.handle, color.map(float_to_byte));
    }

    pub fn set_light_flash(&self, flash_on_duration: f32, flash_off_duration: f32, native: &dyn Native) {
        native.set_light_flash(self.handle, [flash_on_duration, flash_off_duration].map(float_to_byte));
    }

    pub fn has_same_vendor_id(&self, device_info: &NativeDeviceInfo) -> bool {
        self.info.has_same_vendor_id(device_info)
    }

    pub fn has_same_product_id(&self, device_info: &NativeDeviceInfo) -> bool {
        self.info.has_same_product_id(device_info)
    }

    pub fn has_same_version_number(&self, device_info: &NativeDeviceInfo) -> bool {
        self.info.has_same_version_number(device_info)
    }

    pub fn has_same_location(&self, device_info: &NativeDeviceInfo) -> bool {
        self.info.has_same_location(device_info)
    }

    pub fn has_same_serial_number(&self, device_info: &NativeDeviceInfo) -> bool {
        self.info.has_same_serial_number(device_info)
    }
}
