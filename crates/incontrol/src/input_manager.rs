use crate::binding_source_listener::BindingSourceListeners;
use crate::utility::mathf_max;
use crate::x_input_device_manager::HIDDEN_PROFILES;
use crate::{
    ActionIndex, BindingListenOptions, BindingSource, DeviceId, Input, InputDevice, KeyCombo, Platform,
    PlayerActionSet, Tick, TouchManager, UnityInputDevice, UnityInputDeviceManager, XInputDeviceManager,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerActionSetId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceChange {
    Attached(DeviceId),
    Detached(DeviceId),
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
        self.by_sort_order.sort_by_key(|(sort_order, _)| *sort_order);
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
    x_input_device_manager: Option<XInputDeviceManager>,
    unity_input_device_manager: UnityInputDeviceManager,
    touch_manager: Option<TouchManager>,
    touch_devices: Vec<InputDevice>,
    touch_manager_is_told: bool,
    touch_manager_waits_for_setup: bool,
    attached: AttachedDevices,
    player_action_sets: Vec<(PlayerActionSetId, PlayerActionSet)>,
    next_player_action_set: u32,
    binding_source_listeners: BindingSourceListeners,
    pub invert_y_axis: bool,
    pub suspend_in_background: bool,
    command_was_pressed: bool,
    application_is_focused: bool,
    enabled: bool,
    initial_time: f32,
    current_time: f32,
    last_update_time: f32,
    current_tick: u64,
}

impl InputManager {
    pub fn new(platform: Platform, input: &impl Input) -> Self {
        let mut manager = Self {
            x_input_device_manager: platform.is("Windows").then(XInputDeviceManager::new),
            unity_input_device_manager: UnityInputDeviceManager::new(&platform),
            platform,
            touch_manager: None,
            touch_devices: vec![],
            touch_manager_is_told: false,
            touch_manager_waits_for_setup: false,
            attached: AttachedDevices::default(),
            player_action_sets: vec![],
            next_player_action_set: 0,
            binding_source_listeners: BindingSourceListeners::default(),
            invert_y_axis: false,
            suspend_in_background: false,
            command_was_pressed: false,
            application_is_focused: true,
            enabled: true,
            initial_time: 0.0,
            current_time: 0.0,
            last_update_time: 0.0,
            current_tick: 0,
        };
        manager.setup_internal(input);
        manager
    }

    fn setup_internal(&mut self, input: &impl Input) {
        if let Some(own) = &mut self.x_input_device_manager {
            self.unity_input_device_manager.hide_devices_with_profiles(&HIDDEN_PROFILES);
            own.update(input, &mut self.attached);
        }
        self.unity_input_device_manager.reload_devices(input, &mut self.attached);
    }

    pub fn reload(&mut self, input: &impl Input) {
        self.reset_internal(input);
        let Self { invert_y_axis, suspend_in_background, .. } = *self;
        let touch_manager = self.touch_manager.take();
        let fresh = Self::new(self.platform.clone(), input);
        *self = Self { touch_manager, invert_y_axis, suspend_in_background, ..fresh };
    }

    pub fn reset_internal(&mut self, input: &impl Input) {
        for own in self.x_input_device_manager.iter().flat_map(|own| &own.devices) {
            if own.device.is_attached() {
                input.set_vibration(own.device_index, 0.0, 0.0);
            }
        }
        self.attached = AttachedDevices::default();
        self.touch_devices.clear();
        self.touch_manager_is_told = false;
        self.touch_manager_waits_for_setup = false;
        self.player_action_sets.clear();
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
        let x_input = self.x_input_device_manager.iter().flat_map(|own| own.devices.iter().map(|own| &own.device));
        let UnityInputDeviceManager { devices, detached_devices, .. } = &self.unity_input_device_manager;
        let unity = devices.iter().chain(detached_devices).map(|own| &own.device);
        x_input.chain(unity).chain(&self.touch_devices).find(|device| device.id == id)
    }

    pub fn devices_mut(&mut self) -> impl Iterator<Item = &mut InputDevice> {
        let x_input = self.x_input_device_manager.iter_mut().flat_map(|own| &mut own.devices);
        let unity = self.unity_input_device_manager.devices.iter_mut().map(|own| &mut own.device);
        let x_input = x_input.map(|own| &mut own.device).filter(|device| device.is_attached());
        x_input.chain(unity).chain(&mut self.touch_devices)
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
            invert_y_axis: self.invert_y_axis,
        }
    }

    pub fn command_was_pressed(&self) -> bool {
        self.command_was_pressed
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            if !enabled {
                self.clear_input_state();
            }
            self.set_zero_tick_on_all_controls();
            self.enabled = enabled;
        }
    }

    pub fn update_internal(&mut self, input: &impl Input) {
        self.call_on_setup();
        if !self.enabled || self.suspend_in_background && !self.application_is_focused {
            return;
        }
        self.current_tick += 1;
        self.update_current_time(input);
        let delta_time = self.current_time - self.last_update_time;
        self.update_device_managers(input, delta_time);
        let tick = self.tick(input);
        self.update_devices(input, tick, delta_time);
        self.commit_devices(tick);
        self.update_active_device();
        self.update_player_action_sets(input, tick);
        self.last_update_time = self.current_time;
    }

    fn update_current_time(&mut self, input: &impl Input) {
        let realtime_since_startup = input.realtime_since_startup();
        if self.initial_time == 0.0 {
            self.initial_time = realtime_since_startup;
        }
        self.current_time = mathf_max(0.0, realtime_since_startup - self.initial_time);
    }

    fn update_device_managers(&mut self, input: &impl Input, delta_time: f32) {
        if let Some(own) = &mut self.x_input_device_manager {
            own.update(input, &mut self.attached);
        }
        self.unity_input_device_manager.update(input, delta_time, &mut self.attached);
    }

    fn update_devices(&mut self, input: &impl Input, tick: Tick, delta_time: f32) {
        let x_input = self.x_input_device_manager.iter_mut().flat_map(|own| &mut own.devices);
        for own in x_input.filter(|own| own.device.is_attached()) {
            own.update(input, tick);
        }
        for own in &mut self.unity_input_device_manager.devices {
            own.update(input, tick);
        }
        if let Some((touch_manager, device)) = self.touch_manager_and_device() {
            touch_manager.update_device(device, tick, delta_time);
        }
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

    pub(crate) fn unity_device_mut(&mut self, id: DeviceId) -> Option<&mut UnityInputDevice> {
        let UnityInputDeviceManager { devices, detached_devices, .. } = &mut self.unity_input_device_manager;
        devices.iter_mut().chain(detached_devices).find(|own| own.device.id == id)
    }

    pub(crate) fn take_snapshot_on_unknown_devices(&mut self, input: &impl Input) {
        let devices = self.unity_input_device_manager.devices.iter_mut();
        for own in devices.filter(|own| !own.device.is_known) {
            own.take_snapshot(input);
        }
    }

    fn update_player_action_sets(&mut self, input: &impl Input, tick: Tick) {
        let mut sets = std::mem::take(&mut self.player_action_sets);
        for (_, set) in &mut sets {
            set.update(self, input, tick);
        }
        let in_use = |id: DeviceId| sets.iter().any(|(_, set)| set.device == Some(id));
        self.unity_input_device_manager.detached_devices.retain(|own| in_use(own.device.id));
        self.player_action_sets = sets;
    }

    pub fn on_application_focus(&mut self, focus_state: bool) {
        if !focus_state {
            if self.suspend_in_background {
                self.clear_input_state();
            }
            self.set_zero_tick_on_all_controls();
        }
        self.application_is_focused = focus_state;
    }

    pub fn on_level_was_loaded(&mut self, input: &impl Input) {
        self.set_zero_tick_on_all_controls();
        self.update_internal(input);
    }
}
