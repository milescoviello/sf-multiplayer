use std::any::Any;
use std::ops::Deref;
use std::rc::Rc;

use crate::binding_storage::{BindingReader, BindingWriter, BindingsUnreadable};
use crate::{
    BindingListenOptions, BindingSource, BindingSourceType, DeviceId, Input, InputControlType, InputDevice,
    InputDeviceClass, InputDeviceStyle, Listeners, OneAxisInputControl, Tick,
};

const JITTER_THRESHOLD: f32 = 0.05;

pub type UserData = Option<Rc<dyn Any>>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LastInput {
    pub input_type: BindingSourceType,
    pub changed_tick: u64,
    pub device_class: InputDeviceClass,
    pub device_style: InputDeviceStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bound {
    pub source: BindingSource,
    pub to_this_action: bool,
}

#[derive(Clone, Debug)]
pub struct PlayerAction {
    axis: OneAxisInputControl,
    pub name: String,
    pub last_input: LastInput,
    pub user_data: UserData,
    pub on_last_input_type_changed: Listeners,
    pub listen_options: Option<BindingListenOptions>,
    default_bindings: Vec<BindingSource>,
    regular_bindings: Vec<Bound>,
    visible_bindings: Vec<Bound>,
    unbound_sources_asked: usize,
    device: Option<DeviceId>,
    controls_of_the_device: Option<Vec<InputControlType>>,
    active_device: Option<DeviceId>,
}

impl Bound {
    fn is_of_type(&self, source_type: BindingSourceType) -> bool {
        self.to_this_action && self.source.binding_source_type() == source_type
    }

    pub fn lacks_an_action(&self) -> bool {
        !self.to_this_action && matches!(self.source, BindingSource::Device(_) | BindingSource::UnknownDevice(_))
    }
}

impl Deref for PlayerAction {
    type Target = OneAxisInputControl;

    fn deref(&self) -> &OneAxisInputControl {
        &self.axis
    }
}

impl PlayerAction {
    pub(crate) fn new(name: &str, device: Option<&InputDevice>) -> Self {
        let mut action = Self {
            axis: OneAxisInputControl::raw(),
            name: name.to_owned(),
            last_input: LastInput::default(),
            user_data: None,
            on_last_input_type_changed: Listeners::default(),
            listen_options: None,
            default_bindings: vec![],
            regular_bindings: vec![],
            visible_bindings: vec![],
            unbound_sources_asked: 0,
            device: None,
            controls_of_the_device: None,
            active_device: None,
        };
        action.set_device(device);
        action
    }

    fn set_device(&mut self, device: Option<&InputDevice>) {
        let id = device.map(|device| device.id);
        if self.device != id {
            self.device = id;
            self.controls_of_the_device =
                device.map(|device| device.controls().iter().map(|control| control.target).collect());
            self.update_visible_bindings();
        }
    }

    fn is_valid(&self, binding: &Bound) -> bool {
        match binding.source {
            BindingSource::Key(_) | BindingSource::Mouse(_) => true,
            _ => binding.to_this_action && binding.source.is_valid(self.controls_of_the_device.as_deref()),
        }
    }

    pub(crate) fn take_the_unbound_sources_asked(&mut self) -> usize {
        std::mem::take(&mut self.unbound_sources_asked)
    }

    pub(crate) fn update_visible_bindings(&mut self) {
        self.unbound_sources_asked += self.regular_bindings.iter().filter(|binding| binding.lacks_an_action()).count();
        let visible = self.regular_bindings.iter().filter(|binding| self.is_valid(binding));
        self.visible_bindings = visible.copied().collect();
    }

    pub fn device(&self) -> Option<DeviceId> {
        self.device
    }

    pub fn active_device(&self) -> Option<DeviceId> {
        self.active_device
    }

    pub fn bindings(&self) -> &[Bound] {
        &self.visible_bindings
    }

    pub fn unfiltered_bindings(&self) -> impl Iterator<Item = &BindingSource> {
        self.regular_bindings.iter().map(|binding| &binding.source)
    }

    fn index_of(&self, source: &BindingSource) -> Option<usize> {
        self.unfiltered_bindings().position(|own| own == source)
    }

    pub fn add_default_binding(&mut self, source: impl Into<BindingSource>) {
        let source = source.into();
        if !self.default_bindings.contains(&source) {
            self.default_bindings.push(source);
        }
        self.add_binding(source);
    }

    pub fn add_binding(&mut self, source: impl Into<BindingSource>) -> bool {
        self.insert(source.into(), self.regular_bindings.len(), self.visible_bindings.len())
    }

    fn insert(&mut self, source: BindingSource, index: usize, visible_index: usize) -> bool {
        let is_new = self.index_of(&source).is_none();
        if is_new {
            let binding = Bound { source, to_this_action: true };
            self.regular_bindings.insert(index, binding);
            if self.is_valid(&binding) {
                self.visible_bindings.insert(visible_index, binding);
            }
        }
        is_new
    }

    pub fn insert_binding_at(&mut self, index: usize, source: BindingSource) -> bool {
        assert!(index <= self.visible_bindings.len(), "index {index} is out of range for the bindings of this action");
        let Some(before) = self.visible_bindings.get(index) else { return self.add_binding(source) };
        let place = if index == 0 { Some(0) } else { self.index_of(&before.source) };
        self.insert(source, place.unwrap_or(self.regular_bindings.len()), index)
    }

    pub fn replace_binding(&mut self, find_binding: &BindingSource, with_binding: BindingSource) -> bool {
        let Some(index) = self.index_of(find_binding) else { return false };
        let binding = Bound { source: with_binding, to_this_action: true };
        self.regular_bindings[index] = binding;
        if let Some(visible) = self.visible_bindings.iter_mut().find(|own| own.source == *find_binding) {
            *visible = binding;
        }
        true
    }

    pub fn has_binding(&self, source: &BindingSource) -> bool {
        self.index_of(source).is_some_and(|index| self.regular_bindings[index].to_this_action)
    }

    pub(crate) fn find_and_remove_binding(&mut self, source: &BindingSource) {
        if let Some(index) = self.index_of(source).filter(|index| self.regular_bindings[*index].to_this_action) {
            self.regular_bindings.remove(index);
            self.update_visible_bindings();
        }
    }

    pub(crate) fn count_bindings_of_type(&self, source_type: BindingSourceType) -> usize {
        self.regular_bindings.iter().filter(|binding| binding.is_of_type(source_type)).count()
    }

    pub(crate) fn remove_first_binding_of_type(&mut self, source_type: BindingSourceType) {
        if let Some(index) = self.regular_bindings.iter().position(|binding| binding.is_of_type(source_type)) {
            self.regular_bindings.remove(index);
        }
    }

    pub(crate) fn remove_the_first_invalid_binding_or_the_first(&mut self) {
        let invalid = self.regular_bindings.iter().position(|binding| !self.is_valid(binding));
        let removed = self.regular_bindings.remove(invalid.unwrap_or(0));
        self.unbound_sources_asked += usize::from(removed.lacks_an_action());
    }

    pub fn remove_binding(&mut self, source: &BindingSource) {
        if let Some(index) = self.index_of(source) {
            self.remove_binding_at(index);
        }
    }

    pub fn remove_binding_at(&mut self, index: usize) {
        let binding = &mut self.regular_bindings[index];
        let mut visible = self.visible_bindings.iter_mut();
        if let Some(visible) = visible.find(|own| **own == *binding) {
            visible.to_this_action = false;
        }
        binding.to_this_action = false;
    }

    pub fn clear_bindings(&mut self) {
        self.regular_bindings.clear();
        self.visible_bindings.clear();
    }

    pub fn reset_bindings(&mut self) {
        let defaults = self.default_bindings.iter();
        self.regular_bindings = defaults.map(|source| Bound { source: *source, to_this_action: true }).collect();
        self.update_visible_bindings();
    }

    pub(crate) fn clear_input_state(&mut self) {
        self.axis.clear_input_state();
    }

    pub(crate) fn update(
        &mut self,
        device: Option<&InputDevice>,
        owner_is_enabled: bool,
        input: &impl Input,
        tick: Tick,
    ) {
        self.set_device(device);
        let last_update_tick = self.axis.update_tick();
        let mut last_input = self.last_input;
        self.remove_orphaned_bindings();
        for Bound { source, .. } in self.regular_bindings.iter().rev() {
            if self.axis.update_with_value(source.get_value(device, input), tick) {
                last_input = LastInput {
                    input_type: source.binding_source_type(),
                    changed_tick: tick.number,
                    device_class: source.device_class(device),
                    device_style: source.device_style(device),
                };
            }
        }
        self.axis.commit(tick);
        self.axis.enabled = owner_is_enabled;
        let moved = (self.axis.last_value() - self.axis.value()).abs();
        if last_input.changed_tick > self.last_input.changed_tick
            && (last_input.input_type != BindingSourceType::MouseBindingSource || moved >= JITTER_THRESHOLD)
        {
            let is_another_type = last_input.input_type != self.last_input.input_type;
            self.last_input = last_input;
            if is_another_type {
                self.on_last_input_type_changed.tell(last_input.input_type);
            }
        }
        if self.axis.update_tick() > last_update_tick {
            self.active_device = self.device.filter(|_| self.last_input_type_is_device());
        }
    }

    fn last_input_type_is_device(&self) -> bool {
        use BindingSourceType::{DeviceBindingSource, UnknownDeviceBindingSource};
        matches!(self.last_input.input_type, DeviceBindingSource | UnknownDeviceBindingSource)
    }

    pub(crate) fn remove_orphaned_bindings(&mut self) {
        let Self { regular_bindings, visible_bindings, .. } = self;
        regular_bindings.retain(|Bound { source, to_this_action }| {
            if let Some(index) =
                visible_bindings.iter().position(|own| own.source == *source).filter(|_| !to_this_action)
            {
                visible_bindings.remove(index);
            }
            *to_this_action
        });
    }

    pub(crate) fn take_binding(&mut self, found: BindingSource, options: &BindingListenOptions) {
        if let Some(replaced) = options.replace_binding {
            self.replace_binding(&replaced, found);
        } else {
            self.make_room_for(found.binding_source_type(), options);
            self.add_binding(found);
        }
        self.update_visible_bindings();
    }

    fn make_room_for(&mut self, source_type: BindingSourceType, options: &BindingListenOptions) {
        if options.max_allowed_bindings_per_type != 0 {
            while self.count_bindings_of_type(source_type) >= options.max_allowed_bindings_per_type {
                self.remove_first_binding_of_type(source_type);
            }
        } else if options.max_allowed_bindings != 0 {
            while self.regular_bindings.len() >= options.max_allowed_bindings {
                self.remove_the_first_invalid_binding_or_the_first();
            }
        }
    }

    pub(crate) fn save(&mut self, writer: &mut BindingWriter) {
        self.regular_bindings.retain(|binding| binding.to_this_action);
        writer.write_text(&self.name);
        writer.write_number(self.regular_bindings.len() as i32);
        self.unfiltered_bindings().for_each(|source| source.save(writer));
    }

    pub(crate) fn load(&mut self, reader: &mut BindingReader) -> Result<(), BindingsUnreadable> {
        self.clear_bindings();
        for _ in 0..reader.read_number()? {
            if let Some(source) = BindingSource::load(reader)? {
                self.add_binding(source);
            }
        }
        Ok(())
    }
}
