use std::borrow::Cow;
use std::ops::{Deref, DerefMut};

use crate::utility::{target_is_button, target_is_standard};
use crate::{InputControlType, OneAxisInputControl};

#[derive(Clone, Debug)]
pub struct InputControl {
    axis: OneAxisInputControl,
    pub handle: Cow<'static, str>,
    pub target: InputControlType,
    pub passive: bool,
    zero_tick: u64,
}

impl Deref for InputControl {
    type Target = OneAxisInputControl;

    fn deref(&self) -> &OneAxisInputControl {
        &self.axis
    }
}

impl DerefMut for InputControl {
    fn deref_mut(&mut self) -> &mut OneAxisInputControl {
        &mut self.axis
    }
}

impl InputControl {
    pub fn new(handle: impl Into<Cow<'static, str>>, target: InputControlType) -> Self {
        Self { axis: OneAxisInputControl::default(), handle: handle.into(), target, passive: false, zero_tick: 0 }
    }

    pub fn with_passive(handle: impl Into<Cow<'static, str>>, target: InputControlType, passive: bool) -> Self {
        Self { passive, ..Self::new(handle, target) }
    }

    pub fn is_button(&self) -> bool {
        target_is_button(self.target)
    }

    pub fn is_analog(&self) -> bool {
        !self.is_button()
    }

    pub fn is_standard(&self) -> bool {
        target_is_standard(self.target)
    }

    pub(crate) fn is_on_zero_tick(&self) -> bool {
        self.update_tick() == self.zero_tick
    }

    pub(crate) fn set_zero_tick(&mut self) {
        self.zero_tick = self.update_tick();
    }
}
