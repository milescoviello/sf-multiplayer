use std::fmt::Write;

use crate::marshal_utility::copy;
use crate::profiles::NATIVE_PROFILES;
use crate::utility::{array_expand, plugin_file_extension};
use crate::{
    AttachedDevices, DeviceId, Input, InputError, InputManagerOptions, Logger, Native, NativeDeviceInfo,
    NativeInputDevice, NativeInputDeviceProfile, NativeInputOptions, Platform,
};

const FIRST_ID: u32 = 1 << 30;

type FindDetachedDevice = fn(&NativeDeviceInfo, &[NativeInputDevice]) -> Option<usize>;

#[derive(Clone, Debug)]
pub struct NativeInputDeviceManager {
    pub custom_find_detached_device: Option<FindDetachedDevice>,
    pub(crate) attached_devices: Vec<NativeInputDevice>,
    pub(crate) detached_devices: Vec<NativeInputDevice>,
    pub custom_device_profiles: Vec<(&'static str, NativeInputDeviceProfile)>,
    system_device_profiles: Vec<(&'static str, NativeInputDeviceProfile)>,
    device_events: Vec<u32>,
    next_id: u32,
}

impl NativeInputDeviceManager {
    pub fn new(platform: &Platform) -> Self {
        let mut manager = Self {
            custom_find_detached_device: None,
            attached_devices: vec![],
            detached_devices: vec![],
            custom_device_profiles: vec![],
            system_device_profiles: vec![],
            device_events: vec![0; 32],
            next_id: FIRST_ID,
        };
        manager.add_system_device_profiles(platform);
        manager
    }

    pub(crate) fn init(options: &InputManagerOptions, fixed_delta_time: f32, native: &dyn Native) {
        let update_rate = match options.native_input_update_rate {
            0 => (1.0 / f64::from(fixed_delta_time)) as f32 as i32 as u16,
            rate => rate as u16,
        };
        native.init(NativeInputOptions {
            update_rate,
            enable_x_input: options.native_input_enable_x_input,
            prevent_sleep: options.native_input_prevent_sleep,
        });
    }

    pub fn next_power_of_two(x: u32) -> u32 {
        let mut x = x.wrapping_sub(1);
        for shift in [1, 2, 4, 8, 16] {
            x |= x >> shift;
        }
        x.wrapping_add(1)
    }

    pub(crate) fn update(
        &mut self,
        native: &dyn Native,
        attached: &mut AttachedDevices,
        logger: &mut Logger,
    ) -> Result<(), InputError> {
        let source = native.get_device_events();
        if source.is_empty() {
            return Ok(());
        }
        array_expand(&mut self.device_events, source.len());
        copy(&source, &mut self.device_events, source.len());
        let mut events = self.device_events.clone().into_iter();
        let mut next = || events.next().ok_or(InputError::IndexOutOfRange);
        for _ in 0..next()? {
            let handle = next()?;
            let mut text = format!("Attached native device with handle {handle}:\n");
            if let Some(device_info) = native.get_device_info(handle) {
                describe(&device_info, &mut text);
                self.detect_device(handle, device_info, attached)?;
            }
            logger.log_info(text);
        }
        for _ in 0..next()? {
            let handle = next()?;
            logger.log_info(format!("Detached native device with handle {handle}:"));
            if let Some(place) = self.find_attached_device(handle) {
                self.detach_device(place, attached, native);
            } else {
                logger.log_warning(format!("Couldn't find device to detach with handle: {handle}"));
            }
        }
        Ok(())
    }

    fn detect_device(
        &mut self,
        device_handle: u32,
        device_info: NativeDeviceInfo,
        attached: &mut AttachedDevices,
    ) -> Result<(), InputError> {
        let profile = self.profile_for(&device_info).map(|(_, profile)| profile.clone());
        if let Some(place) = self.find_detached_device(&device_info) {
            self.detached_devices[place].initialize(device_handle, device_info, profile)?;
            let device = self.detached_devices.remove(place);
            self.attach_device(device, attached);
        } else {
            let mut device = NativeInputDevice::new(DeviceId(self.next_id));
            self.next_id += 1;
            device.initialize(device_handle, device_info, profile)?;
            self.attach_device(device, attached);
        }
        Ok(())
    }

    fn attach_device(&mut self, mut device: NativeInputDevice, attached: &mut AttachedDevices) {
        attached.attach_device(&mut device.device);
        self.attached_devices.push(device);
    }

    fn detach_device(&mut self, place: usize, attached: &mut AttachedDevices, native: &dyn Native) {
        let mut device = self.attached_devices.remove(place);
        attached.detach_device(&mut device.device);
        device.vibrate(0.0, 0.0, native);
        self.detached_devices.push(device);
    }

    pub fn device(&self, id: DeviceId) -> Option<&NativeInputDevice> {
        self.attached_devices.iter().chain(&self.detached_devices).find(|own| own.device.id == id)
    }

    fn find_attached_device(&self, device_handle: u32) -> Option<usize> {
        self.attached_devices.iter().position(|device| device.handle() == device_handle)
    }

    fn find_detached_device(&self, device_info: &NativeDeviceInfo) -> Option<usize> {
        let find = self.custom_find_detached_device.unwrap_or(system_find_detached_device);
        find(device_info, &self.detached_devices)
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
        let all = || self.custom_device_profiles.iter().chain(&self.system_device_profiles);
        let matches = |own: &&(_, NativeInputDeviceProfile)| own.1.matches(device_info);
        all().find(matches).or_else(|| all().find(|(_, profile)| profile.last_resort_matches(device_info)))
    }

    pub fn device_mut(&mut self, id: DeviceId) -> Option<&mut NativeInputDevice> {
        self.attached_devices.iter_mut().chain(&mut self.detached_devices).find(|own| own.device.id == id)
    }

    pub(crate) fn check_platform_support(
        platform: &Platform,
        input: &impl Input,
        errors: &mut Vec<String>,
        logger: &mut Logger,
    ) -> bool {
        if !platform.is("Windows") && !platform.is("Mac") {
            return false;
        }
        let Some(native) = input.native() else {
            let extension = plugin_file_extension();
            errors.push(format!("InControlNative{extension} could not be found or is missing a dependency."));
            return false;
        };
        let version = native.get_version_info();
        logger.log_info(format!("InControl Native (version {}.{}.{})", version.major, version.minor, version.patch));
        true
    }
}

fn describe(info: &NativeDeviceInfo, text: &mut String) {
    let lines = [
        ("Name", info.name.clone()),
        ("Driver Type", info.driver_type.name().to_owned()),
        ("Location ID", info.location.clone()),
        ("Serial Number", info.serial_number.clone()),
        ("Vendor ID", format!("0x{:x}", info.vendor_id)),
        ("Product ID", format!("0x{:x}", info.product_id)),
        ("Version Number", format!("0x{:x}", info.version_number)),
        ("Buttons", info.num_buttons.to_string()),
        ("Analogs", info.num_analogs.to_string()),
    ];
    for (name, value) in lines {
        writeln!(text, "{name}: {value}").expect("a string takes all");
    }
}

fn system_find_detached_device(info: &NativeDeviceInfo, detached_devices: &[NativeInputDevice]) -> Option<usize> {
    let is_the_model = |own: &NativeInputDevice| own.has_same_vendor_id(info) && own.has_same_product_id(info);
    let place = |is_it: &dyn Fn(&NativeInputDevice) -> bool| detached_devices.iter().position(is_it);
    place(&|own| is_the_model(own) && own.has_same_serial_number(info))
        .or_else(|| place(&|own| is_the_model(own) && own.has_same_location(info)))
        .or_else(|| place(&|own| is_the_model(own) && own.has_same_version_number(info)))
        .or_else(|| place(&|own| own.has_same_location(info)))
}
