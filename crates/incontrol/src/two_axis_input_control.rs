use crate::utility::{apply_circular_dead_zone, clamp01, mathf_max};
use crate::{InputError, OneAxisInputControl, Tick, Vector2};

#[derive(Clone, Debug)]
pub struct TwoAxisInputControl {
    sensitivity: f32,
    lower_dead_zone: f32,
    upper_dead_zone: f32,
    state_threshold: f32,
    pub raw: bool,
    this_state: bool,
    last_state: bool,
    this_value: Vector2,
    last_value: Vector2,
    clear_input_state: bool,
    pub left: OneAxisInputControl,
    pub right: OneAxisInputControl,
    pub up: OneAxisInputControl,
    pub down: OneAxisInputControl,
    update_tick: u64,
    has_changed: bool,
}

impl Default for TwoAxisInputControl {
    fn default() -> Self {
        Self {
            sensitivity: 1.0,
            lower_dead_zone: 0.0,
            upper_dead_zone: 1.0,
            state_threshold: 0.0,
            raw: false,
            this_state: false,
            last_state: false,
            this_value: Vector2::ZERO,
            last_value: Vector2::ZERO,
            clear_input_state: false,
            left: OneAxisInputControl::default(),
            right: OneAxisInputControl::default(),
            up: OneAxisInputControl::default(),
            down: OneAxisInputControl::default(),
            update_tick: 0,
            has_changed: false,
        }
    }
}

impl TwoAxisInputControl {
    pub(crate) fn raw() -> Self {
        Self { raw: true, ..Self::default() }
    }

    pub fn update_tick(&self) -> u64 {
        self.update_tick
    }

    pub(crate) fn set_update_tick(&mut self, update_tick: u64) {
        self.update_tick = update_tick;
    }

    pub fn has_changed(&self) -> bool {
        self.has_changed
    }

    pub fn is_pressed(&self) -> bool {
        self.this_state
    }

    pub fn last_state(&self) -> bool {
        self.last_state
    }

    pub fn was_pressed(&self) -> bool {
        self.this_state && !self.last_state
    }

    pub fn was_released(&self) -> bool {
        !self.this_state && self.last_state
    }

    pub fn value(&self) -> Vector2 {
        self.this_value
    }

    pub fn last_value(&self) -> Vector2 {
        self.last_value
    }

    pub fn angle(&self) -> f32 {
        self.this_value.angle()
    }

    fn sides_mut(&mut self) -> [&mut OneAxisInputControl; 4] {
        [&mut self.left, &mut self.right, &mut self.up, &mut self.down]
    }

    pub fn sensitivity(&self) -> f32 {
        self.sensitivity
    }

    pub fn set_sensitivity(&mut self, value: f32) {
        self.sensitivity = clamp01(value);
        self.sides_mut().into_iter().for_each(|side| side.set_sensitivity(value));
    }

    pub fn state_threshold(&self) -> f32 {
        self.state_threshold
    }

    pub fn set_state_threshold(&mut self, value: f32) {
        self.state_threshold = clamp01(value);
        self.sides_mut().into_iter().for_each(|side| side.set_state_threshold(value));
    }

    pub fn lower_dead_zone(&self) -> f32 {
        self.lower_dead_zone
    }

    pub fn set_lower_dead_zone(&mut self, value: f32) {
        self.lower_dead_zone = clamp01(value);
        self.sides_mut().into_iter().for_each(|side| side.set_lower_dead_zone(value));
    }

    pub fn upper_dead_zone(&self) -> f32 {
        self.upper_dead_zone
    }

    pub fn set_upper_dead_zone(&mut self, value: f32) {
        self.upper_dead_zone = clamp01(value);
        self.sides_mut().into_iter().for_each(|side| side.set_upper_dead_zone(value));
    }

    pub fn clear_input_state(&mut self) {
        self.sides_mut().into_iter().for_each(OneAxisInputControl::clear_input_state);
        self.last_state = false;
        self.last_value = Vector2::ZERO;
        self.this_state = false;
        self.this_value = Vector2::ZERO;
        self.clear_input_state = true;
    }

    pub fn filter(&mut self, control: &Self, tick: Tick) -> Result<(), InputError> {
        let Vector2 { x, y } = control.this_value;
        if self.left.is_ahead_of(tick) {
            self.take_the_axes(x, y);
            return Err(InputError::EarlierTick);
        }
        self.update_with_axes(x, y, tick);
        Ok(())
    }

    fn take_the_axes(&mut self, x: f32, y: f32) {
        self.last_state = self.this_state;
        self.last_value = self.this_value;
        self.this_value = if self.raw {
            Vector2 { x, y }
        } else {
            apply_circular_dead_zone(x, y, self.lower_dead_zone, self.upper_dead_zone)
        };
    }

    pub fn update_with_axes(&mut self, x: f32, y: f32, tick: Tick) {
        self.take_the_axes(x, y);
        let Vector2 { x, y } = self.this_value;
        self.left.commit_with_value(mathf_max(0.0, -x), tick);
        self.right.commit_with_value(mathf_max(0.0, x), tick);
        let (up, down) = tick.up_and_down(y);
        self.up.commit_with_value(up, tick);
        self.down.commit_with_value(down, tick);
        self.this_state =
            self.up.is_pressed() || self.down.is_pressed() || self.left.is_pressed() || self.right.is_pressed();
        if self.clear_input_state {
            self.last_state = self.this_state;
            self.last_value = self.this_value;
            self.clear_input_state = false;
            self.has_changed = false;
        } else {
            self.has_changed = !self.this_value.is_the_same_as(self.last_value);
            if self.has_changed {
                self.update_tick = tick.number;
            }
        }
    }
}
