use crate::binding_storage::{BindingReader, BindingWriter, BindingsUnreadable};
use crate::{
    BindingListenOptions, BindingSource, BindingSourceRejectionType, Bound, DeviceId, Directions, FoundBinding, Input,
    InputDevice, InputManager, LastInput, Listeners, LogMessageType, PlayerAction, PlayerOneAxisAction,
    PlayerTwoAxisAction, Tick, UserData,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActionIndex(pub(crate) usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TwoAxisActionIndex(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OneAxisActionIndex(usize);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BindingChange {
    Added(ActionIndex, Bound),
    Rejected(ActionIndex, BindingSource, BindingSourceRejectionType),
}

#[derive(Clone, Debug)]
pub struct PlayerActionSet {
    pub last_input: LastInput,
    pub user_data: UserData,
    pub on_last_input_type_changed: Listeners,
    actions: Vec<PlayerAction>,
    one_axis_actions: Vec<PlayerOneAxisAction>,
    two_axis_actions: Vec<PlayerTwoAxisAction>,
    pub device: Option<DeviceId>,
    pub include_devices: Vec<DeviceId>,
    pub exclude_devices: Vec<DeviceId>,
    pub enabled: bool,
    pub listen_options: BindingListenOptions,
    listen_with_action: Option<ActionIndex>,
    binding_changes: Vec<BindingChange>,
    update_tick: u64,
    active_device: Option<DeviceId>,
}

impl Default for PlayerActionSet {
    fn default() -> Self {
        Self {
            last_input: LastInput::default(),
            user_data: None,
            on_last_input_type_changed: Listeners::default(),
            actions: vec![],
            one_axis_actions: vec![],
            two_axis_actions: vec![],
            device: None,
            include_devices: vec![],
            exclude_devices: vec![],
            enabled: true,
            listen_options: BindingListenOptions::default(),
            listen_with_action: None,
            binding_changes: vec![],
            update_tick: 0,
            active_device: None,
        }
    }
}

impl PlayerActionSet {
    pub fn create_player_action(&mut self, name: &str, manager: &InputManager) -> ActionIndex {
        assert!(self.get_player_action_by_name(name).is_none(), "action {name} already exists in this set");
        self.actions.push(PlayerAction::new(name, self.find_active_device(manager)));
        ActionIndex(self.actions.len() - 1)
    }

    pub fn create_one_axis_player_action(
        &mut self,
        negative_action: ActionIndex,
        positive_action: ActionIndex,
    ) -> OneAxisActionIndex {
        self.one_axis_actions.push(PlayerOneAxisAction::new(negative_action, positive_action));
        OneAxisActionIndex(self.one_axis_actions.len() - 1)
    }

    pub fn create_two_axis_player_action(&mut self, actions: Directions) -> TwoAxisActionIndex {
        self.two_axis_actions.push(PlayerTwoAxisAction::new(actions));
        TwoAxisActionIndex(self.two_axis_actions.len() - 1)
    }

    pub fn actions(&self) -> &[PlayerAction] {
        &self.actions
    }

    pub fn action(&self, index: ActionIndex) -> &PlayerAction {
        &self.actions[index.0]
    }

    pub fn action_mut(&mut self, index: ActionIndex) -> &mut PlayerAction {
        &mut self.actions[index.0]
    }

    pub fn one_axis_action(&self, index: OneAxisActionIndex) -> &PlayerOneAxisAction {
        &self.one_axis_actions[index.0]
    }

    pub fn one_axis_action_mut(&mut self, index: OneAxisActionIndex) -> &mut PlayerOneAxisAction {
        &mut self.one_axis_actions[index.0]
    }

    pub fn two_axis_action(&self, index: TwoAxisActionIndex) -> &PlayerTwoAxisAction {
        &self.two_axis_actions[index.0]
    }

    pub fn two_axis_action_mut(&mut self, index: TwoAxisActionIndex) -> &mut PlayerTwoAxisAction {
        &mut self.two_axis_actions[index.0]
    }

    pub fn get_player_action_by_name(&self, action_name: &str) -> Option<&PlayerAction> {
        self.actions.iter().find(|action| action.name == action_name)
    }

    pub fn update_tick(&self) -> u64 {
        self.update_tick
    }

    pub fn active_device(&self) -> Option<DeviceId> {
        self.active_device
    }

    pub(crate) fn update(&mut self, manager: &mut InputManager, input: &impl Input, tick: Tick) {
        let device = self.device.or_else(|| self.find_active_device(manager).map(|device| device.id));
        let mut last_input = self.last_input;
        for index in (0..self.actions.len()).map(ActionIndex) {
            let device = device.and_then(|id| manager.device(id));
            self.actions[index.0].update(device, self.enabled, input, tick);
            self.complain_about_unbound_sources(index, manager);
            self.detect_bindings(index, manager, input);
            self.complain_about_unbound_sources(index, manager);
            let action = &self.actions[index.0];
            if action.update_tick() > self.update_tick {
                self.update_tick = action.update_tick();
                self.active_device = action.active_device();
            }
            if action.last_input.changed_tick > last_input.changed_tick {
                last_input = action.last_input;
            }
        }
        for action in &mut self.one_axis_actions {
            action.update(&self.actions, tick);
        }
        for action in &mut self.two_axis_actions {
            action.update(&self.actions, tick);
        }
        let is_another_type = last_input.input_type != self.last_input.input_type;
        self.last_input = last_input;
        if is_another_type {
            self.on_last_input_type_changed.tell(last_input.input_type);
        }
    }

    fn complain_about_unbound_sources(&mut self, index: ActionIndex, manager: &mut InputManager) {
        for _ in 0..self.actions[index.0].take_the_unbound_sources_asked() {
            let text = "Cannot query property 'IsValid' for unbound BindingSource.".to_owned();
            manager.logs.log_to_the_engine(LogMessageType::Error, text);
        }
    }

    pub(crate) fn start_listening_for_binding(&mut self, index: ActionIndex, replaced: Option<BindingSource>) {
        let options = self.actions[index.0].listen_options.as_mut().unwrap_or(&mut self.listen_options);
        options.replace_binding = replaced;
        self.listen_with_action = Some(index);
    }

    pub fn is_listening_for_binding(&self, index: ActionIndex) -> bool {
        self.listen_with_action == Some(index)
    }

    pub fn stop_listening_for_binding(&mut self, index: ActionIndex) {
        self.listen_with_action = self.listen_with_action.filter(|own| *own != index);
    }

    pub fn take_binding_changes(&mut self) -> Vec<BindingChange> {
        std::mem::take(&mut self.binding_changes)
    }

    fn detect_bindings(&mut self, index: ActionIndex, manager: &mut InputManager, input: &impl Input) {
        if !self.is_listening_for_binding(index) {
            return;
        }
        let action = &self.actions[index.0];
        let options = action.listen_options.unwrap_or(self.listen_options);
        let found = manager.listen(&options, action.device(), input);
        let Some(found) = found else { return };
        match options.call_on_binding_found(action, &found) {
            FoundBinding::Take => {}
            FoundBinding::Ignore => return,
            FoundBinding::StopListening => return self.stop_listening_for_binding(index),
        }
        let is_redundant = action.has_binding(&found);
        if !is_redundant && options.unset_duplicate_bindings_on_set {
            self.remove_binding(&found);
        }
        let is_rejected = if is_redundant {
            options.reject_redundant_bindings
        } else {
            !options.allow_duplicate_bindings_per_set && self.has_binding(&found)
        };
        if is_rejected {
            let rejection = BindingSourceRejectionType::DuplicateBindingOnActionSet;
            self.binding_changes.push(BindingChange::Rejected(index, found, rejection));
            return;
        }
        self.stop_listening_for_binding(index);
        if !is_redundant {
            self.actions[index.0].take_binding(found, &options);
        }
        let binding = Bound { source: found, to_this_action: !is_redundant };
        self.binding_changes.push(BindingChange::Added(index, binding));
    }

    pub fn save(&mut self) -> String {
        let mut writer = BindingWriter::new(self.actions.len());
        for action in &mut self.actions {
            action.save(&mut writer);
        }
        writer.into_base64()
    }

    pub fn load(&mut self, data: &str) -> Result<(), BindingsUnreadable> {
        self.try_to_load(data).inspect_err(|_| self.reset())
    }

    fn try_to_load(&mut self, data: &str) -> Result<(), BindingsUnreadable> {
        let mut reader = BindingReader::new(data)?;
        for _ in 0..reader.read_number()? {
            let name = reader.read_text()?;
            if let Some(action) = self.actions.iter_mut().find(|action| action.name == name) {
                action.load(&mut reader)?;
            }
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.actions.iter_mut().for_each(PlayerAction::reset_bindings);
    }

    fn find_active_device<'a>(&self, manager: &'a InputManager) -> Option<&'a InputDevice> {
        if self.include_devices.is_empty() && self.exclude_devices.is_empty() {
            return manager.active_device();
        }
        let may_be_used = |device: &&InputDevice| {
            !self.exclude_devices.contains(&device.id)
                && (self.include_devices.is_empty() || self.include_devices.contains(&device.id))
        };
        manager.devices().filter(may_be_used).fold(None, |latest: Option<&InputDevice>, device| {
            let latest_tick = latest.map_or(0, InputDevice::last_change_tick);
            if device.last_change_tick() > latest_tick { Some(device) } else { latest }
        })
    }

    pub fn clear_input_state(&mut self) {
        self.actions.iter_mut().for_each(PlayerAction::clear_input_state);
        self.one_axis_actions.iter_mut().for_each(PlayerOneAxisAction::clear_input_state);
        self.two_axis_actions.iter_mut().for_each(PlayerTwoAxisAction::clear_input_state);
    }

    pub fn has_binding(&self, source: &BindingSource) -> bool {
        self.actions.iter().any(|action| action.has_binding(source))
    }

    pub fn remove_binding(&mut self, source: &BindingSource) {
        self.actions.iter_mut().for_each(|action| action.find_and_remove_binding(source));
    }
}
