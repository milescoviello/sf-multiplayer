use std::borrow::Cow;

use crate::InputControlType::{
    self, Command, DPadDown, DPadLeft, DPadRight, DPadUp, DPadX, DPadY, LeftStickDown, LeftStickLeft, LeftStickRight,
    LeftStickUp, LeftStickX, LeftStickY, RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightStickX,
    RightStickY,
};
use crate::utility::{apply_circular_dead_zone, apply_separate_dead_zone, mathf_max, mathf_min, value_from_sides};
use crate::{
    Guid, InputControl, InputDeviceClass, InputDeviceStyle, InputError, OneAxisInputControl, Tick, TwoAxisInputControl,
    Vector2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeviceId(pub(crate) u32);

impl DeviceId {
    pub(crate) const OF_NO_DEVICE: Self = Self((1 << 31) - 1);

    pub fn number(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug)]
pub struct InputDevice {
    pub id: DeviceId,
    pub guid: Guid,
    pub name: String,
    pub meta: String,
    pub sort_order: i32,
    pub device_class: InputDeviceClass,
    pub device_style: InputDeviceStyle,
    pub is_known: bool,
    last_change_tick: u64,
    is_attached: bool,
    raw_sticks: bool,
    controls: Vec<InputControl>,
    pub left_stick: TwoAxisInputControl,
    pub right_stick: TwoAxisInputControl,
    pub d_pad: TwoAxisInputControl,
}

type Update = fn(&mut OneAxisInputControl, f32, Tick) -> bool;

struct Sides {
    left: InputControlType,
    right: InputControlType,
    up: InputControlType,
    down: InputControlType,
    x: InputControlType,
    y: InputControlType,
}

const LEFT_STICK: Sides = Sides {
    left: LeftStickLeft,
    right: LeftStickRight,
    up: LeftStickUp,
    down: LeftStickDown,
    x: LeftStickX,
    y: LeftStickY,
};
const RIGHT_STICK: Sides = Sides {
    left: RightStickLeft,
    right: RightStickRight,
    up: RightStickUp,
    down: RightStickDown,
    x: RightStickX,
    y: RightStickY,
};
const D_PAD: Sides = Sides { left: DPadLeft, right: DPadRight, up: DPadUp, down: DPadDown, x: DPadX, y: DPadY };

const ALIASES: [(InputControlType, &str); 7] = [
    (LeftStickX, "Left Stick X"),
    (LeftStickY, "Left Stick Y"),
    (RightStickX, "Right Stick X"),
    (RightStickY, "Right Stick Y"),
    (DPadX, "DPad X"),
    (DPadY, "DPad Y"),
    (Command, "Command"),
];

impl InputDevice {
    pub(crate) fn with_raw_sticks(id: DeviceId, name: &str) -> Self {
        Self { raw_sticks: true, ..Self::new(id, name) }
    }

    pub(crate) fn new(id: DeviceId, name: &str) -> Self {
        Self {
            id,
            guid: Guid::new_guid(),
            name: name.to_owned(),
            meta: String::new(),
            sort_order: i32::MAX,
            device_class: InputDeviceClass::Unknown,
            device_style: InputDeviceStyle::Unknown,
            is_known: true,
            last_change_tick: 0,
            is_attached: false,
            raw_sticks: false,
            controls: Vec::with_capacity(32),
            left_stick: TwoAxisInputControl::default(),
            right_stick: TwoAxisInputControl::default(),
            d_pad: TwoAxisInputControl::default(),
        }
    }

    pub fn last_change_tick(&self) -> u64 {
        self.last_change_tick
    }

    pub fn is_attached(&self) -> bool {
        self.is_attached
    }

    pub fn controls(&self) -> &[InputControl] {
        &self.controls
    }

    pub fn controls_mut(&mut self) -> &mut [InputControl] {
        &mut self.controls
    }

    fn buttons(&self) -> impl Iterator<Item = &InputControl> {
        self.controls.iter().filter(|control| control.is_button())
    }

    pub fn any_button(&self) -> Option<&InputControl> {
        self.buttons().find(|control| control.is_pressed())
    }

    pub fn any_button_is_pressed(&self) -> bool {
        self.any_button().is_some()
    }

    pub fn any_button_was_pressed(&self) -> bool {
        self.buttons().any(|control| control.was_pressed())
    }

    pub fn any_button_was_released(&self) -> bool {
        self.buttons().any(|control| control.was_released())
    }

    pub fn command_is_pressed(&self) -> bool {
        self.is_known && self.get_control(Command).is_some_and(|command| command.is_pressed())
    }

    pub fn command_was_pressed(&self) -> bool {
        self.is_known && self.get_control(Command).is_some_and(|command| command.was_pressed())
    }

    pub fn command_was_released(&self) -> bool {
        self.is_known && self.get_control(Command).is_some_and(|command| command.was_released())
    }

    pub fn direction(&self) -> &TwoAxisInputControl {
        if self.d_pad.update_tick() <= self.left_stick.update_tick() { &self.left_stick } else { &self.d_pad }
    }

    pub(crate) fn on_attached(&mut self) {
        self.is_attached = true;
        self.add_alias_controls();
    }

    pub(crate) fn on_detached(&mut self) {
        self.is_attached = false;
        self.remove_alias_controls();
    }

    fn add_alias_controls(&mut self) {
        self.remove_alias_controls();
        if self.is_known {
            for (target, handle) in ALIASES {
                self.add_control(target, handle);
            }
        }
    }

    fn remove_alias_controls(&mut self) {
        self.left_stick = TwoAxisInputControl::default();
        self.right_stick = TwoAxisInputControl::default();
        self.d_pad = TwoAxisInputControl::default();
        self.controls.retain(|control| ALIASES.iter().all(|(alias, _)| *alias != control.target));
    }

    pub fn has_control(&self, control_type: InputControlType) -> bool {
        self.get_control(control_type).is_some()
    }

    pub fn get_control(&self, control_type: InputControlType) -> Option<&InputControl> {
        self.controls.iter().find(|control| control.target == control_type)
    }

    pub(crate) fn value_of(&self, control_type: InputControlType) -> f32 {
        self.get_control(control_type).map_or(0.0, |control| control.value())
    }

    pub(crate) fn control_mut(&mut self, control_type: InputControlType) -> Option<&mut InputControl> {
        self.controls.iter_mut().find(|control| control.target == control_type)
    }

    pub(crate) fn add_control(
        &mut self,
        control_type: InputControlType,
        handle: impl Into<Cow<'static, str>>,
    ) -> &mut InputControl {
        let known = self.controls.iter().position(|control| control.target == control_type);
        let place = known.unwrap_or_else(|| {
            self.controls.push(InputControl::new(handle, control_type));
            self.controls.len() - 1
        });
        &mut self.controls[place]
    }

    pub(crate) fn add_analog(
        &mut self,
        control_type: InputControlType,
        handle: impl Into<Cow<'static, str>>,
        [lower_dead_zone, upper_dead_zone]: [f32; 2],
    ) {
        let control = self.add_control(control_type, handle);
        control.set_lower_dead_zone(lower_dead_zone);
        control.set_upper_dead_zone(upper_dead_zone);
    }

    pub(crate) fn has_to_be_committed(&self, tick: Tick) -> Result<(), InputError> {
        let is_pending = self.controls.iter().any(|control| control.has_to_be_committed(tick));
        if is_pending { Err(InputError::PendingTickNotCommitted) } else { Ok(()) }
    }

    pub(crate) fn clear_controls(&mut self) {
        self.controls.clear();
    }

    pub fn get_control_by_name(&self, control_name: &str) -> Option<&InputControl> {
        let number = get_input_control_type_by_name(control_name)?;
        self.get_control(InputControlType::at(number.cast_unsigned())?)
    }

    pub fn clear_input_state(&mut self) {
        self.left_stick.clear_input_state();
        self.right_stick.clear_input_state();
        self.d_pad.clear_input_state();
        self.controls.iter_mut().for_each(|control| control.clear_input_state());
    }

    pub(crate) fn set_zero_tick(&mut self) {
        self.controls.iter_mut().for_each(InputControl::set_zero_tick);
    }

    pub(crate) fn update_with_state(&mut self, control_type: InputControlType, state: bool, tick: Tick) {
        if let Some(control) = self.control_mut(control_type) {
            control.update_with_state(state, tick);
        }
    }

    pub(crate) fn update_with_value(&mut self, control_type: InputControlType, value: f32, tick: Tick) {
        if let Some(control) = self.control_mut(control_type) {
            control.update_with_value(value, tick);
        }
    }

    fn update_stick(&mut self, sides: &Sides, value: Vector2, tick: Tick, update: Update) {
        let (up, down) = tick.up_and_down(value.y);
        let (left, right) = (mathf_max(0.0, -value.x), mathf_max(0.0, value.x));
        for (side, value) in [(sides.left, left), (sides.right, right), (sides.up, up), (sides.down, down)] {
            if let Some(control) = self.control_mut(side) {
                update(control, value, tick);
            }
        }
    }

    fn commit_stick(&mut self, sides: &Sides, tick: Tick) {
        for side in [sides.up, sides.down, sides.left, sides.right] {
            if let Some(control) = self.control_mut(side) {
                control.commit(tick);
            }
        }
    }

    pub(crate) fn update_left_stick_with_value(&mut self, value: Vector2, tick: Tick) {
        self.update_stick(&LEFT_STICK, value, tick, OneAxisInputControl::update_with_value);
    }

    pub(crate) fn update_left_stick_with_raw_value(&mut self, value: Vector2, tick: Tick) {
        self.update_stick(&LEFT_STICK, value, tick, OneAxisInputControl::update_with_raw_value);
    }

    pub(crate) fn commit_left_stick(&mut self, tick: Tick) {
        self.commit_stick(&LEFT_STICK, tick);
    }

    pub(crate) fn update_right_stick_with_value(&mut self, value: Vector2, tick: Tick) {
        self.update_stick(&RIGHT_STICK, value, tick, OneAxisInputControl::update_with_value);
    }

    pub(crate) fn update_right_stick_with_raw_value(&mut self, value: Vector2, tick: Tick) {
        self.update_stick(&RIGHT_STICK, value, tick, OneAxisInputControl::update_with_raw_value);
    }

    pub(crate) fn commit_right_stick(&mut self, tick: Tick) {
        self.commit_stick(&RIGHT_STICK, tick);
    }

    pub(crate) fn request_activation(&mut self, current_tick: u64) {
        self.last_change_tick = current_tick;
    }

    fn any_command_control_is_pressed(&self) -> bool {
        let command_controls = InputControlType::Back..=InputControlType::Power;
        self.controls.iter().any(|control| command_controls.contains(&control.target) && control.is_pressed())
    }

    fn next_vector(&self, sides: &Sides, tick: Tick, apply: fn(f32, f32, f32, f32) -> Vector2) -> Vector2 {
        let next = |side| self.get_control(side).map_or(0.0, |control| control.next_raw_value());
        let (low, high) = if tick.invert_y_axis { (sides.up, sides.down) } else { (sides.down, sides.up) };
        let x = value_from_sides(next(sides.left), next(sides.right));
        let y = value_from_sides(next(low), next(high));
        let all = [sides.left, sides.right, sides.up, sides.down].map(|side| self.get_control(side));
        if self.raw_sticks || all.iter().flatten().any(|control| control.raw) {
            return Vector2 { x, y };
        }
        let lower = all.map(|control| control.map_or(0.0, |control| control.lower_dead_zone()));
        let upper = all.map(|control| control.map_or(1.0, |control| control.upper_dead_zone()));
        apply(x, y, lower.into_iter().fold(0.0, mathf_max), upper.into_iter().fold(1.0, mathf_min))
    }

    fn commit_raw(&mut self, control_type: InputControlType, value: f32, tick: Tick) {
        if let Some(control) = self.control_mut(control_type) {
            control.raw = true;
            control.commit_with_value(value, tick);
        }
    }

    fn take_over(&mut self, sides: &Sides, vector: Vector2, values: [f32; 4], tick: Tick) {
        self.commit_raw(sides.x, vector.x, tick);
        self.commit_raw(sides.y, vector.y, tick);
        for (side, value) in [sides.left, sides.right, sides.up, sides.down].into_iter().zip(values) {
            if let Some(control) = self.control_mut(side) {
                control.set_value(value, tick);
            }
        }
    }

    fn process_left_stick(&mut self, tick: Tick) {
        let vector = self.next_vector(&LEFT_STICK, tick, apply_circular_dead_zone);
        let values = follow(&mut self.left_stick, vector, tick);
        self.take_over(&LEFT_STICK, vector, values, tick);
    }

    fn process_right_stick(&mut self, tick: Tick) {
        let vector = self.next_vector(&RIGHT_STICK, tick, apply_circular_dead_zone);
        let values = follow(&mut self.right_stick, vector, tick);
        self.take_over(&RIGHT_STICK, vector, values, tick);
    }

    fn process_d_pad(&mut self, tick: Tick) {
        let vector = self.next_vector(&D_PAD, tick, apply_separate_dead_zone);
        let values = follow(&mut self.d_pad, vector, tick);
        self.take_over(&D_PAD, vector, values, tick);
    }

    pub(crate) fn commit(&mut self, tick: Tick) {
        if self.is_known {
            self.process_left_stick(tick);
            self.process_right_stick(tick);
            self.process_d_pad(tick);
        }
        for control in &mut self.controls {
            control.commit(tick);
            if control.has_changed() && !control.passive {
                self.last_change_tick = tick.number;
            }
        }
        if self.is_known {
            let pressed = self.any_command_control_is_pressed();
            if let Some(command) = self.control_mut(Command) {
                command.commit_with_state(pressed, tick);
            }
        }
    }
}

fn follow(stick: &mut TwoAxisInputControl, vector: Vector2, tick: Tick) -> [f32; 4] {
    stick.raw = true;
    stick.update_with_axes(vector.x, vector.y, tick);
    [stick.left.value(), stick.right.value(), stick.up.value(), stick.down.value()]
}

pub fn get_input_control_type_by_name(input_control_name: &str) -> Option<i32> {
    let named = |name: &str| InputControlType::ALL.iter().find(|own| own.name() == name).map(|own| *own as i32);
    let mut parts = input_control_name.split(',').map(str::trim);
    let number = parts.try_fold(0, |all, name| Some(all | named(name)?));
    number.or_else(|| input_control_name.trim().parse().ok())
}
