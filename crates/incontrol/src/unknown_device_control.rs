use std::fmt;

use crate::binding_storage::{BindingReader, BindingWriter, BindingsUnreadable};
use crate::utility::target_is_button;
use crate::{InputControlType, InputDevice, InputRange};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnknownDeviceControl {
    pub control: InputControlType,
    pub source_range: InputRange,
}

impl UnknownDeviceControl {
    pub const NONE: Self = Self { control: InputControlType::None, source_range: InputRange::NONE };

    pub fn is_button(&self) -> bool {
        target_is_button(self.control)
    }

    pub fn is_analog(&self) -> bool {
        !self.is_button()
    }

    pub fn index(&self) -> i32 {
        self.control as i32 - if self.is_button() { 500 } else { 400 }
    }

    pub fn hash_code(&self) -> i32 {
        self.control as i32 ^ self.source_range.range_type() as i32
    }

    pub(crate) fn get_value(&self, device: Option<&InputDevice>) -> f32 {
        let value = device.map_or(0.0, |device| device.value_of(self.control));
        InputRange::remap(value, &self.source_range, &InputRange::ZERO_TO_ONE)
    }

    pub(crate) fn save(&self, writer: &mut BindingWriter) {
        writer.write_number(self.control as i32);
        writer.write_number(self.source_range.range_type() as i32);
    }

    pub(crate) fn load(reader: &mut BindingReader) -> Result<Self, BindingsUnreadable> {
        Ok(Self { control: reader.read_control()?, source_range: reader.read_one_of(&InputRange::BY_TYPE)? })
    }
}

impl fmt::Display for UnknownDeviceControl {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "UnknownDeviceControl( {}, {:?} )", self.control.name(), self.source_range.range_type())
    }
}
