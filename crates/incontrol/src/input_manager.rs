use sf_runtime::sort;

use crate::binding_source_listener::BindingSourceListeners;
use crate::driven_device::Driven;
use crate::profiles::UNITY_PROFILES;
use crate::utility::mathf_max;
use crate::x_input_device_manager::HIDDEN_PROFILES;
use crate::{
    ActionIndex, BindingListenOptions, BindingSource, Color, DeviceId, DrivenDevice, Input, InputDevice, InputError,
    KeyCombo, LogMessageType, Logs, Native, NativeInputDevice, NativeInputDeviceManager, Platform, PlayerActionSet,
    Tick, TouchManager, UnityInputDevice, UnityInputDeviceManager, UnityInputDeviceProfile, UnknownDeviceControl,
    XInputDeviceManager,
};

const FIRST_ID_OF_CUSTOM_DEVICES: u32 = 1 << 31;
const FIRST_ID_OF_DRIVEN_DEVICES: u32 = 3 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerActionSetId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceChange {
    Attached(DeviceId),
    Detached(DeviceId),
    ActiveDeviceChanged(Option<DeviceId>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputManagerOptions {
    pub invert_y_axis: bool,
    pub suspend_in_background: bool,
    pub enable_i_cade: bool,
    pub enable_x_input: bool,
    pub x_input_update_rate: u32,
    pub x_input_buffer_size: u32,
    pub enable_native_input: bool,
    pub native_input_enable_x_input: bool,
    pub native_input_prevent_sleep: bool,
    pub native_input_update_rate: u32,
}

impl Default for InputManagerOptions {
    fn default() -> Self {
        Self {
            invert_y_axis: false,
            suspend_in_background: false,
            enable_i_cade: false,
            enable_x_input: true,
            x_input_update_rate: 0,
            x_input_buffer_size: 0,
            enable_native_input: false,
            native_input_enable_x_input: true,
            native_input_prevent_sleep: false,
            native_input_update_rate: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AttachedDevices {
    by_sort_order: Vec<(i32, DeviceId)>,
    active_device: Option<DeviceId>,
    changes: Vec<DeviceChange>,
}

impl AttachedDevices {
    pub(crate) fn attach_device(&mut self, device: &mut InputDevice) {
        self.by_sort_order.push((device.sort_order, device.id));
        sort(&mut self.by_sort_order, &|(one, _), (other, _)| one.cmp(other));
        device.on_attached();
        self.changes.push(DeviceChange::Attached(device.id));
    }

    pub(crate) fn detach_device(&mut self, device: &mut InputDevice) {
        self.by_sort_order.retain(|(_, id)| *id != device.id);
        self.active_device = self.active_device.filter(|id| *id != device.id);
        device.on_detached();
        self.changes.push(DeviceChange::Detached(device.id));
    }
}

#[derive(Debug)]
pub struct InputManager {
    platform: Platform,
    pub options: InputManagerOptions,
    pub logs: Logs,
    native_input_device_manager: Option<NativeInputDeviceManager>,
    x_input_device_manager: Option<XInputDeviceManager>,
    unity_input_device_manager: Option<UnityInputDeviceManager>,
    custom_devices: Vec<UnityInputDevice>,
    driven_devices: Vec<Driven>,
    driven_devices_at_the_setup: Vec<Driven>,
    next_driven_device: u32,
    touch_manager: Option<TouchManager>,
    touch_devices: Vec<InputDevice>,
    touch_manager_is_told: bool,
    touch_manager_waits_for_setup: bool,
    attached: AttachedDevices,
    player_action_sets: Vec<(PlayerActionSetId, PlayerActionSet)>,
    next_player_action_set: u32,
    binding_source_listeners: BindingSourceListeners,
    command_was_pressed: bool,
    is_setup: bool,
    application_is_focused: bool,
    enabled: bool,
    initial_time: f32,
    current_time: f32,
    last_update_time: f32,
    current_tick: u64,
}

impl InputManager {
    pub fn new(platform: Platform, input: &impl Input) -> Self {
        let mut manager = Self::not_set_up(platform);
        manager.setup_internal(input).expect("only the native library can bring a device that fails");
        manager
    }

    pub fn not_set_up(platform: Platform) -> Self {
        Self {
            platform,
            options: InputManagerOptions::default(),
            logs: Logs::default(),
            native_input_device_manager: None,
            x_input_device_manager: None,
            unity_input_device_manager: None,
            custom_devices: vec![],
            driven_devices: vec![],
            driven_devices_at_the_setup: vec![],
            next_driven_device: FIRST_ID_OF_DRIVEN_DEVICES,
            touch_manager: None,
            touch_devices: vec![],
            touch_manager_is_told: false,
            touch_manager_waits_for_setup: false,
            attached: AttachedDevices::default(),
            player_action_sets: vec![],
            next_player_action_set: 0,
            binding_source_listeners: BindingSourceListeners::default(),
            command_was_pressed: false,
            is_setup: false,
            application_is_focused: true,
            enabled: false,
            initial_time: 0.0,
            current_time: 0.0,
            last_update_time: 0.0,
            current_tick: 0,
        }
    }

    pub fn platform(&self) -> &str {
        &self.platform.name
    }

    pub fn is_setup(&self) -> bool {
        self.is_setup
    }

    pub fn setup_internal(&mut self, input: &impl Input) -> Result<bool, InputError> {
        if self.is_setup {
            return Ok(false);
        }
        self.enabled = true;
        self.initial_time = 0.0;
        self.current_time = 0.0;
        self.last_update_time = 0.0;
        self.current_tick = 0;
        self.application_is_focused = true;
        self.player_action_sets.clear();
        self.is_setup = true;
        let is_native = self.options.enable_native_input && self.enable_native_input(input);
        if is_native {
            self.update_native_devices(input)?;
        }
        let has_x_input = self.options.enable_x_input && !is_native && self.enable_x_input(input);
        self.call_on_setup();
        if !is_native {
            let mut manager = UnityInputDeviceManager::new(&self.platform);
            if has_x_input {
                manager.hide_devices_with_profiles(&HIDDEN_PROFILES);
            }
            manager.reload_devices(input, &mut self.attached, &mut self.logs);
            self.unity_input_device_manager = Some(manager);
        }
        Ok(true)
    }

    fn enable_x_input(&mut self, input: &impl Input) -> bool {
        let mut errors = vec![];
        let imports = input.x_input();
        let is_supported = XInputDeviceManager::check_platform_support(&self.platform, imports.as_deref(), &mut errors);
        if let Some(imports) = imports.filter(|_| is_supported) {
            let mut manager = XInputDeviceManager::new(&self.options, input.fixed_delta_time(), imports);
            manager.update(&mut self.attached);
            self.x_input_device_manager = Some(manager);
        }
        for error in errors {
            self.logs.logger.log_error(error);
        }
        is_supported
    }

    fn enable_native_input(&mut self, input: &impl Input) -> bool {
        let mut errors = vec![];
        if NativeInputDeviceManager::check_platform_support(&self.platform, input, &mut errors, &mut self.logs.logger) {
            if let Some(native) = input.native() {
                NativeInputDeviceManager::init(&self.options, input.fixed_delta_time(), native);
            }
            self.native_input_device_manager = Some(NativeInputDeviceManager::new(&self.platform));
            return true;
        }
        for error in errors {
            self.logs
                .log_to_the_engine(LogMessageType::Error, format!("Error enabling NativeInputDeviceManager: {error}"));
        }
        false
    }

    fn update_native_devices(&mut self, input: &impl Input) -> Result<(), InputError> {
        match (&mut self.native_input_device_manager, input.native()) {
            (Some(own), Some(native)) => own.update(native, &mut self.attached, &mut self.logs.logger),
            _ => Ok(()),
        }
    }

    pub fn attach_custom_device(&mut self, profile: UnityInputDeviceProfile) {
        if !profile.is_supported_on_this_platform(&self.platform) {
            return;
        }
        let id = DeviceId(FIRST_ID_OF_CUSTOM_DEVICES + self.custom_devices.len() as u32);
        let mut own = UnityInputDevice::new(id, Some(profile), 0, "");
        self.attached.attach_device(&mut own.device);
        self.custom_devices.push(own);
    }

    pub fn attach_at_the_setup(&mut self, by: Box<dyn DrivenDevice>) -> DeviceId {
        let id = DeviceId(self.next_driven_device);
        self.next_driven_device += 1;
        let mut device = InputDevice::new(id, by.name());
        by.add_the_controls(&mut device);
        self.driven_devices_at_the_setup.push(Driven { device, by });
        id
    }

    pub fn detach_driven_device(&mut self, id: DeviceId) {
        for own in self.driven_devices.iter_mut().filter(|own| own.device.id == id && own.device.is_attached()) {
            self.attached.detach_device(&mut own.device);
        }
        self.driven_devices_at_the_setup.retain(|own| own.device.id != id);
    }

    pub(crate) fn attach_devices_with_profiles(&mut self, custom_profiles: &[String]) {
        for name in custom_profiles {
            if let Some((_, make)) = UNITY_PROFILES.iter().find(|(own, _)| own == name) {
                self.attach_custom_device(make());
            } else {
                let text = format!("Cannot find class for custom profile: {name}");
                self.logs.log_to_the_engine(LogMessageType::Error, text);
            }
        }
    }

    pub fn native_input_device_manager(&self) -> Option<&NativeInputDeviceManager> {
        self.native_input_device_manager.as_ref()
    }

    pub fn native_input_device_manager_mut(&mut self) -> Option<&mut NativeInputDeviceManager> {
        self.native_input_device_manager.as_mut()
    }

    pub fn unity_input_device_manager_mut(&mut self) -> Option<&mut UnityInputDeviceManager> {
        self.unity_input_device_manager.as_mut()
    }

    pub fn x_input_device_manager(&mut self) -> Option<&mut XInputDeviceManager> {
        self.x_input_device_manager.as_mut()
    }

    pub fn unity_input_device_manager(&self) -> Option<&UnityInputDeviceManager> {
        self.unity_input_device_manager.as_ref()
    }

    pub fn reload(&mut self, input: &impl Input) -> Result<bool, InputError> {
        self.reset_internal(input);
        self.setup_internal(input)
    }

    pub fn reset_internal(&mut self, input: &impl Input) {
        if self.native_input_device_manager.is_some()
            && let Some(native) = input.native()
        {
            native.stop();
        }
        self.attached.by_sort_order.iter().for_each(|(_, id)| self.stop_vibration(*id, input));
        self.native_input_device_manager = None;
        if let Some(mut own) = self.x_input_device_manager.take() {
            own.destroy();
        }
        self.unity_input_device_manager = None;
        self.custom_devices.clear();
        self.driven_devices.clear();
        self.driven_devices_at_the_setup.clear();
        self.attached = AttachedDevices::default();
        self.touch_devices.clear();
        self.touch_manager_is_told = false;
        self.touch_manager_waits_for_setup = false;
        self.player_action_sets.clear();
        self.is_setup = false;
    }

    pub fn add_touch_manager(&mut self, touch_manager: TouchManager) -> bool {
        let is_the_first = self.touch_manager.is_none();
        if is_the_first {
            self.touch_manager = Some(touch_manager);
            self.enable_touch_manager();
        }
        is_the_first
    }

    pub fn enable_touch_manager(&mut self) {
        if let Some(touch_manager) = &mut self.touch_manager {
            touch_manager.on_enable();
            self.touch_manager_is_told = true;
            self.touch_manager_waits_for_setup = true;
        }
    }

    pub fn disable_touch_manager(&mut self) {
        if let Some(touch_manager) = &mut self.touch_manager {
            touch_manager.reset();
            self.touch_manager_is_told = false;
            self.touch_manager_waits_for_setup = false;
        }
    }

    pub fn touch_manager(&self) -> Option<&TouchManager> {
        self.touch_manager.as_ref()
    }

    pub fn touch_manager_mut(&mut self) -> Option<&mut TouchManager> {
        self.touch_manager.as_mut()
    }

    fn call_on_setup(&mut self) {
        for mut own in std::mem::take(&mut self.driven_devices_at_the_setup) {
            self.attached.attach_device(&mut own.device);
            self.driven_devices.push(own);
        }
        if !std::mem::take(&mut self.touch_manager_waits_for_setup) {
            return;
        }
        if let Some(touch_manager) = &mut self.touch_manager {
            let id = DeviceId(u32::MAX - self.touch_devices.len() as u32);
            let mut device = TouchManager::create_device(id);
            self.attached.attach_device(&mut device);
            self.touch_devices.push(device);
            touch_manager.setup(id);
        }
    }

    fn touch_manager_and_device(&mut self) -> Option<(&mut TouchManager, &mut InputDevice)> {
        let touch_manager = self.touch_manager.as_mut().filter(|_| self.touch_manager_is_told)?;
        let device = self.touch_devices.iter_mut().find(|device| Some(device.id) == touch_manager.device())?;
        Some((touch_manager, device))
    }

    pub fn devices(&self) -> impl Iterator<Item = &InputDevice> {
        self.attached.by_sort_order.iter().filter_map(|(_, id)| self.device(*id))
    }

    pub fn device(&self, id: DeviceId) -> Option<&InputDevice> {
        let native = self.native_input_device_manager.iter();
        let native = native.flat_map(|own| own.attached_devices.iter().chain(&own.detached_devices));
        let x_input = self.x_input_device_manager.iter().flat_map(|own| own.devices.iter().map(|own| &own.device));
        let unity = self.unity_input_device_manager.iter();
        let unity = unity.flat_map(|own| own.devices.iter().chain(&own.detached_devices)).chain(&self.custom_devices);
        let all = native.map(|own| &own.device).chain(x_input).chain(unity.map(|own| &own.device));
        let driven = self.driven_devices.iter().map(|own| &own.device);
        all.chain(driven).chain(&self.touch_devices).find(|device| device.id == id)
    }

    pub fn devices_mut(&mut self) -> impl Iterator<Item = &mut InputDevice> {
        let native = self.native_input_device_manager.iter_mut().flat_map(|own| &mut own.attached_devices);
        let x_input = self.x_input_device_manager.iter_mut().flat_map(|own| &mut own.devices);
        let x_input = x_input.map(|own| &mut own.device).filter(|device| device.is_attached());
        let unity = self.unity_input_device_manager.iter_mut().flat_map(|own| &mut own.devices);
        let unity = unity.chain(&mut self.custom_devices).map(|own| &mut own.device);
        let driven = self.driven_devices.iter_mut().map(|own| &mut own.device).filter(|device| device.is_attached());
        native.map(|own| &mut own.device).chain(x_input).chain(unity).chain(driven).chain(&mut self.touch_devices)
    }

    pub fn active_device(&self) -> Option<&InputDevice> {
        self.attached.active_device.and_then(|id| self.device(id))
    }

    pub fn take_device_changes(&mut self) -> Vec<DeviceChange> {
        std::mem::take(&mut self.attached.changes)
    }

    pub fn tick(&self, input: &impl Input) -> Tick {
        Tick {
            number: self.current_tick,
            realtime_since_startup: input.realtime_since_startup(),
            invert_y_axis: self.options.invert_y_axis,
        }
    }

    pub fn command_was_pressed(&self) -> bool {
        self.command_was_pressed
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), InputError> {
        if self.enabled == enabled {
            return Ok(());
        }
        if !enabled {
            self.clear_input_state();
        }
        self.set_zero_tick_on_all_controls();
        if enabled {
            if !self.is_setup {
                return Err(InputError::NotSetUp);
            }
            self.call_on_setup();
        }
        self.enabled = enabled;
        Ok(())
    }

    pub fn update_internal(&mut self, input: &impl Input) -> Result<bool, InputError> {
        if !self.is_setup {
            return Err(InputError::NotSetUp);
        }
        self.call_on_setup();
        if !self.enabled || self.options.suspend_in_background && !self.application_is_focused {
            return Ok(false);
        }
        self.current_tick += 1;
        self.update_current_time(input);
        let delta_time = self.current_time - self.last_update_time;
        self.update_device_managers(input, delta_time)?;
        self.command_was_pressed = false;
        let tick = self.tick(input);
        self.update_devices(input, tick, delta_time)?;
        self.commit_devices(tick);
        self.update_active_device();
        self.update_player_action_sets(input, tick);
        self.last_update_time = self.current_time;
        Ok(true)
    }

    fn update_current_time(&mut self, input: &impl Input) {
        let realtime_since_startup = input.realtime_since_startup();
        if self.initial_time == 0.0 {
            self.initial_time = realtime_since_startup;
        }
        self.current_time = mathf_max(0.0, realtime_since_startup - self.initial_time);
    }

    fn update_device_managers(&mut self, input: &impl Input, delta_time: f32) -> Result<(), InputError> {
        self.update_native_devices(input)?;
        if let Some(own) = &mut self.x_input_device_manager {
            own.update(&mut self.attached);
        }
        if let Some(own) = &mut self.unity_input_device_manager {
            own.update(input, delta_time, &mut self.attached, &mut self.logs);
        }
        Ok(())
    }

    fn update_devices(&mut self, input: &impl Input, tick: Tick, delta_time: f32) -> Result<(), InputError> {
        if let (Some(own), Some(native)) = (&mut self.native_input_device_manager, input.native()) {
            for own in &mut own.attached_devices {
                own.update(native, input, tick)?;
            }
        }
        let x_input = self.x_input_device_manager.iter_mut().flat_map(|own| &mut own.devices);
        for own in x_input.filter(|own| own.device.is_attached()) {
            own.update(tick);
        }
        let unity = self.unity_input_device_manager.iter_mut().flat_map(|own| &mut own.devices);
        for own in unity.chain(&mut self.custom_devices) {
            own.update(input, tick)?;
        }
        for own in self.driven_devices.iter_mut().filter(|own| own.device.is_attached()) {
            own.by.update(&mut own.device, input, tick, delta_time);
        }
        if let Some((touch_manager, device)) = self.touch_manager_and_device() {
            touch_manager.update_device(device, tick, delta_time);
        }
        Ok(())
    }

    fn commit_devices(&mut self, tick: Tick) {
        let mut command_was_pressed = false;
        for device in self.devices_mut() {
            device.commit(tick);
            command_was_pressed |= device.command_was_pressed();
        }
        self.command_was_pressed = command_was_pressed;
        if let Some((touch_manager, device)) = self.touch_manager_and_device() {
            touch_manager.commit_device(device, tick);
        }
    }

    fn update_active_device(&mut self) {
        let mut active = self.active_device().map_or((0, None), |device| (device.last_change_tick(), Some(device.id)));
        for device in self.devices() {
            if device.last_change_tick() > active.0 {
                active = (device.last_change_tick(), Some(device.id));
            }
        }
        if active.1 != self.attached.active_device {
            self.attached.changes.push(DeviceChange::ActiveDeviceChanged(active.1));
        }
        self.attached.active_device = active.1;
    }

    fn set_zero_tick_on_all_controls(&mut self) {
        self.devices_mut().for_each(InputDevice::set_zero_tick);
    }

    pub fn clear_input_state(&mut self) {
        self.devices_mut().for_each(InputDevice::clear_input_state);
        self.player_action_sets.iter_mut().for_each(|(_, set)| set.clear_input_state());
        self.attached.active_device = None;
    }

    pub fn attach_player_action_set(&mut self, set: PlayerActionSet) -> PlayerActionSetId {
        let id = PlayerActionSetId(self.next_player_action_set);
        self.next_player_action_set += 1;
        self.player_action_sets.push((id, set));
        id
    }

    pub fn detach_player_action_set(&mut self, id: PlayerActionSetId) {
        self.player_action_sets.retain(|(own, _)| *own != id);
    }

    pub fn player_action_set(&self, id: PlayerActionSetId) -> Option<&PlayerActionSet> {
        self.player_action_sets.iter().find(|(own, _)| *own == id).map(|(_, set)| set)
    }

    pub fn player_action_set_mut(&mut self, id: PlayerActionSetId) -> Option<&mut PlayerActionSet> {
        self.player_action_sets.iter_mut().find(|(own, _)| *own == id).map(|(_, set)| set)
    }

    pub fn any_key_is_pressed(&self, input: &impl Input) -> bool {
        KeyCombo::detect(true, input).include_count() > 0
    }

    pub fn listen_for_binding(
        &mut self,
        id: PlayerActionSetId,
        action: ActionIndex,
        replaced: Option<BindingSource>,
        input: &impl Input,
    ) {
        if let Some(set) = self.player_action_set_mut(id) {
            set.start_listening_for_binding(action, replaced);
        }
        let mut listeners = self.binding_source_listeners;
        listeners.reset(self, input);
        self.binding_source_listeners = listeners;
    }

    pub(crate) fn listen(
        &mut self,
        options: &BindingListenOptions,
        device: Option<DeviceId>,
        input: &impl Input,
    ) -> Option<BindingSource> {
        let mut listeners = self.binding_source_listeners;
        let found = listeners.listen(options, device, self, input);
        self.binding_source_listeners = listeners;
        found
    }

    pub(crate) fn get_first_pressed(&mut self, id: DeviceId, input: &impl Input) -> Option<UnknownDeviceControl> {
        let native = self.native_input_device_manager.iter_mut().flat_map(|own| &mut own.attached_devices);
        let unity = self.unity_input_device_manager.iter_mut();
        let mut unity = unity.flat_map(|own| own.devices.iter_mut().chain(&mut own.detached_devices));
        if let Some(own) = unity.find(|own| own.device.id == id) {
            return own.get_first_pressed(input);
        }
        native.filter(|own| own.device.id == id).find_map(NativeInputDevice::get_first_pressed)
    }

    pub(crate) fn take_snapshot_on_unknown_devices(&mut self, input: &impl Input) {
        let native = self.native_input_device_manager.iter_mut().flat_map(|own| &mut own.attached_devices);
        native.filter(|own| !own.device.is_known).for_each(NativeInputDevice::take_snapshot);
        let unity = self.unity_input_device_manager.iter_mut().flat_map(|own| &mut own.devices);
        for own in unity.filter(|own| !own.device.is_known) {
            own.take_snapshot(input);
        }
    }

    pub fn vibrate(&self, id: DeviceId, left_motor: f32, right_motor: f32, input: &impl Input) {
        let x_input = self.x_input_device_manager.iter().flat_map(|own| &own.devices);
        if let Some(own) = x_input.into_iter().find(|own| own.device.id == id) {
            own.vibrate(left_motor, right_motor);
        } else if let Some((own, native)) = self.native_device(id, input) {
            own.vibrate(left_motor, right_motor, native);
        }
    }

    fn native_device<'a, I: Input>(
        &'a self,
        id: DeviceId,
        input: &'a I,
    ) -> Option<(&'a NativeInputDevice, &'a dyn Native)> {
        Some((self.native_input_device_manager.as_ref()?.device(id)?, input.native()?))
    }

    pub fn vibrate_evenly(&self, id: DeviceId, intensity: f32, input: &impl Input) {
        self.vibrate(id, intensity, intensity, input);
    }

    pub fn stop_vibration(&self, id: DeviceId, input: &impl Input) {
        self.vibrate_evenly(id, 0.0, input);
    }

    pub fn set_light_color(&self, id: DeviceId, color: [f32; 3], input: &impl Input) {
        if let Some((own, native)) = self.native_device(id, input) {
            own.set_light_color(color, native);
        }
    }

    pub fn set_light_to_color(&self, id: DeviceId, [red, green, blue, alpha]: Color, input: &impl Input) {
        self.set_light_color(id, [red * alpha, green * alpha, blue * alpha], input);
    }

    pub fn set_light_flash(&self, id: DeviceId, flash_on_duration: f32, flash_off_duration: f32, input: &impl Input) {
        if let Some((own, native)) = self.native_device(id, input) {
            own.set_light_flash(flash_on_duration, flash_off_duration, native);
        }
    }

    pub fn stop_light_flash(&self, id: DeviceId, input: &impl Input) {
        self.set_light_flash(id, 1.0, 0.0, input);
    }

    fn update_player_action_sets(&mut self, input: &impl Input, tick: Tick) {
        let mut sets = std::mem::take(&mut self.player_action_sets);
        for (_, set) in &mut sets {
            set.update(self, input, tick);
        }
        let in_use = |id: DeviceId| sets.iter().any(|(_, set)| set.device == Some(id));
        if let Some(own) = &mut self.unity_input_device_manager {
            let is_news = |id: DeviceId| self.attached.changes.contains(&DeviceChange::Detached(id));
            own.detached_devices.retain(|own| in_use(own.device.id) || is_news(own.device.id));
        }
        self.player_action_sets = sets;
    }

    pub fn on_application_focus(&mut self, focus_state: bool) {
        if !focus_state {
            if self.options.suspend_in_background {
                self.clear_input_state();
            }
            self.set_zero_tick_on_all_controls();
        }
        self.application_is_focused = focus_state;
    }

    pub fn on_level_was_loaded(&mut self, input: &impl Input) -> Result<bool, InputError> {
        self.set_zero_tick_on_all_controls();
        self.update_internal(input)
    }
}
