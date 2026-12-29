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

    pub(crate) fn get_value(&self, device: Option<&InputDevice>) -> f32 {
        let value = device.map_or(0.0, |device| device.value_of(self.control));
        InputRange::remap(value, &self.source_range, &InputRange::ZERO_TO_ONE)
    }

    pub(crate) fn save(&self, writer: &mut BindingWriter) {
        writer.write_number(self.control as i32);
        let source_range = InputRange::BY_TYPE.iter().position(|range| *range == self.source_range);
        writer.write_number(source_range.unwrap_or_default() as i32);
    }

    pub(crate) fn load(reader: &mut BindingReader) -> Result<Self, BindingsUnreadable> {
        Ok(Self { control: reader.read_control()?, source_range: reader.read_one_of(&InputRange::BY_TYPE)? })
    }
}
