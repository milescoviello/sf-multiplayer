use crate::utility::{apply_dead_zone, clamp01, mathf_max, mathf_min, value_from_sides};
use crate::{InputControl, InputControlState, Tick};

#[derive(Clone, Debug)]
pub struct OneAxisInputControl {
    sensitivity: f32,
    lower_dead_zone: f32,
    upper_dead_zone: f32,
    state_threshold: f32,
    pub first_repeat_delay: f32,
    pub repeat_delay: f32,
    pub raw: bool,
    pub(crate) enabled: bool,
    pending_tick: u64,
    pending_commit: bool,
    next_repeat_time: f32,
    was_repeated: bool,
    clear_input_state: bool,
    last_state: InputControlState,
    next_state: InputControlState,
    this_state: InputControlState,
    update_tick: u64,
}

impl Default for OneAxisInputControl {
    fn default() -> Self {
        Self {
            sensitivity: 1.0,
            lower_dead_zone: 0.0,
            upper_dead_zone: 1.0,
            state_threshold: 0.0,
            first_repeat_delay: 0.8,
            repeat_delay: 0.1,
            raw: false,
            enabled: true,
            pending_tick: 0,
            pending_commit: false,
            next_repeat_time: 0.0,
            was_repeated: false,
            clear_input_state: false,
            last_state: InputControlState::default(),
            next_state: InputControlState::default(),
            this_state: InputControlState::default(),
            update_tick: 0,
        }
    }
}

impl OneAxisInputControl {
    pub(crate) fn raw() -> Self {
        Self { raw: true, ..Self::default() }
    }

    pub fn update_tick(&self) -> u64 {
        self.update_tick
    }

    pub(crate) fn set_update_tick(&mut self, update_tick: u64) {
        self.update_tick = update_tick;
    }

    pub fn is_pressed(&self) -> bool {
        self.enabled && self.this_state.state
    }

    pub fn last_state(&self) -> bool {
        self.enabled && self.last_state.state
    }

    pub fn was_pressed(&self) -> bool {
        self.is_pressed() && !self.last_state.state
    }

    pub fn was_released(&self) -> bool {
        self.last_state() && !self.this_state.state
    }

    pub fn was_repeated(&self) -> bool {
        self.enabled && self.was_repeated
    }

    pub fn has_changed(&self) -> bool {
        self.enabled && !self.this_state.is_the_same_as(self.last_state)
    }

    fn if_enabled(&self, value: f32) -> f32 {
        if self.enabled { value } else { 0.0 }
    }

    pub fn value(&self) -> f32 {
        self.if_enabled(self.this_state.value)
    }

    pub fn last_value(&self) -> f32 {
        self.if_enabled(self.last_state.value)
    }

    pub fn raw_value(&self) -> f32 {
        self.if_enabled(self.this_state.raw_value)
    }

    pub(crate) fn next_raw_value(&self) -> f32 {
        self.if_enabled(self.next_state.raw_value)
    }

    pub fn sensitivity(&self) -> f32 {
        self.sensitivity
    }

    pub fn set_sensitivity(&mut self, value: f32) {
        self.sensitivity = clamp01(value);
    }

    pub fn lower_dead_zone(&self) -> f32 {
        self.lower_dead_zone
    }

    pub fn set_lower_dead_zone(&mut self, value: f32) {
        self.lower_dead_zone = clamp01(value);
    }

    pub fn upper_dead_zone(&self) -> f32 {
        self.upper_dead_zone
    }

    pub fn set_upper_dead_zone(&mut self, value: f32) {
        self.upper_dead_zone = clamp01(value);
    }

    pub fn state_threshold(&self) -> f32 {
        self.state_threshold
    }

    pub fn set_state_threshold(&mut self, value: f32) {
        self.state_threshold = clamp01(value);
    }

    fn start(&mut self, update_tick: u64) {
        self.last_state = self.this_state;
        self.next_state = InputControlState::default();
        self.pending_tick = update_tick;
        self.pending_commit = true;
    }

    pub(crate) fn has_to_be_committed(&self, tick: Tick) -> bool {
        self.pending_commit && tick.number > self.pending_tick
    }

    pub(crate) fn is_ahead_of(&self, tick: Tick) -> bool {
        tick.number < self.pending_tick
    }

    fn prepare_for_update(&mut self, update_tick: u64) {
        debug_assert!(update_tick >= self.pending_tick, "a control cannot go back to an earlier tick");
        debug_assert!(!self.pending_commit || update_tick == self.pending_tick, "the last tick was not committed");
        if update_tick > self.pending_tick {
            self.start(update_tick);
        }
    }

    pub fn update_with_state(&mut self, state: bool, tick: Tick) -> bool {
        self.prepare_for_update(tick.number);
        self.next_state.set_state(state || self.next_state.state);
        state
    }

    pub fn update_with_value(&mut self, value: f32, tick: Tick) -> bool {
        self.prepare_for_update(tick.number);
        let is_stronger = value.abs() > self.next_state.raw_value.abs();
        if is_stronger {
            self.next_state.raw_value = value;
            let value =
                if self.raw { value } else { apply_dead_zone(value, self.lower_dead_zone, self.upper_dead_zone) };
            self.next_state.set_value(value, self.state_threshold);
        }
        is_stronger
    }

    pub(crate) fn update_with_raw_value(&mut self, value: f32, tick: Tick) -> bool {
        self.raw = true;
        self.update_with_value(value, tick)
    }

    pub(crate) fn set_value(&mut self, value: f32, tick: Tick) {
        if tick.number > self.pending_tick {
            self.start(tick.number);
        }
        self.next_state.raw_value = value;
        self.next_state.set_value(value, self.state_threshold);
    }

    pub fn clear_input_state(&mut self) {
        self.last_state = InputControlState::default();
        self.this_state = InputControlState::default();
        self.next_state = InputControlState::default();
        self.was_repeated = false;
        self.clear_input_state = true;
    }

    pub fn commit(&mut self, tick: Tick) {
        self.pending_commit = false;
        self.this_state = self.next_state;
        if self.clear_input_state {
            self.last_state = self.next_state;
            self.update_tick = self.pending_tick;
            self.clear_input_state = false;
            return;
        }
        let (before, now) = (self.last_state.state, self.this_state.state);
        self.was_repeated = false;
        if before && !now {
            self.next_repeat_time = 0.0;
        } else if now && !before {
            self.next_repeat_time = tick.realtime_since_startup + self.first_repeat_delay;
        } else if now && tick.realtime_since_startup >= self.next_repeat_time {
            self.was_repeated = true;
            self.next_repeat_time = tick.realtime_since_startup + self.repeat_delay;
        }
        if !self.this_state.is_the_same_as(self.last_state) {
            self.update_tick = self.pending_tick;
        }
    }

    pub fn commit_with_state(&mut self, state: bool, tick: Tick) {
        self.update_with_state(state, tick);
        self.commit(tick);
    }

    pub fn commit_with_value(&mut self, value: f32, tick: Tick) {
        self.update_with_value(value, tick);
        self.commit(tick);
    }

    pub fn commit_with_sides(&mut self, negative_side: &InputControl, positive_side: &InputControl, tick: Tick) {
        self.set_lower_dead_zone(mathf_max(negative_side.lower_dead_zone(), positive_side.lower_dead_zone()));
        self.set_upper_dead_zone(mathf_min(negative_side.upper_dead_zone(), positive_side.upper_dead_zone()));
        self.raw = negative_side.raw || positive_side.raw;
        self.commit_with_value(value_from_sides(negative_side.raw_value(), positive_side.raw_value()), tick);
    }
}
