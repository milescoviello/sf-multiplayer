use crate::binding_storage::{BindingReader, BindingWriter, BindingsUnreadable};
use crate::utility::{is_not_zero, target_is_standard};
use crate::{
    Input, InputControlType, InputDevice, InputDeviceClass, InputDeviceStyle, InputRange, Key, KeyCombo, Mouse,
    UnknownDeviceControl,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BindingSourceType {
    #[default]
    None,
    DeviceBindingSource,
    KeyBindingSource,
    MouseBindingSource,
    UnknownDeviceBindingSource,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BindingSource {
    Device(InputControlType),
    Key(KeyCombo),
    Mouse(Mouse),
    UnknownDevice(UnknownDeviceControl),
}

impl From<InputControlType> for BindingSource {
    fn from(control: InputControlType) -> Self {
        Self::Device(control)
    }
}

impl From<Key> for BindingSource {
    fn from(key: Key) -> Self {
        Self::Key(KeyCombo::with(&[key]))
    }
}

impl From<Mouse> for BindingSource {
    fn from(control: Mouse) -> Self {
        Self::Mouse(control)
    }
}

impl BindingSource {
    pub fn binding_source_type(&self) -> BindingSourceType {
        match self {
            Self::Device(_) => BindingSourceType::DeviceBindingSource,
            Self::Key(_) => BindingSourceType::KeyBindingSource,
            Self::Mouse(_) => BindingSourceType::MouseBindingSource,
            Self::UnknownDevice(_) => BindingSourceType::UnknownDeviceBindingSource,
        }
    }

    pub fn name(&self, device: Option<&InputDevice>) -> String {
        let handle = |control: InputControlType| {
            let found = device.and_then(|device| device.get_control(control));
            found.map_or_else(|| control.name(), |control| control.handle.clone().into_owned())
        };
        match self {
            Self::Device(control) => handle(*control),
            Self::Key(combo) => combo.name(),
            Self::Mouse(control) => format!("{control:?}"),
            Self::UnknownDevice(own) => {
                let side = match own.source_range {
                    InputRange::ZERO_TO_MINUS_ONE => "Negative ",
                    InputRange::ZERO_TO_ONE => "Positive ",
                    _ => "",
                };
                format!("{side}{}", handle(own.control))
            }
        }
    }

    pub fn device_name<'a>(&self, device: Option<&'a InputDevice>) -> &'a str {
        match self {
            Self::Device(_) => device.map_or("Controller", |device| &device.name),
            Self::Key(_) => "Keyboard",
            Self::Mouse(_) => "Mouse",
            Self::UnknownDevice(_) => device.map_or("Unknown Controller", |device| &device.name),
        }
    }

    pub fn device_class(&self, device: Option<&InputDevice>) -> InputDeviceClass {
        match self {
            Self::Device(_) => device.map_or(InputDeviceClass::Unknown, |device| device.device_class),
            Self::Key(_) => InputDeviceClass::Keyboard,
            Self::Mouse(_) => InputDeviceClass::Mouse,
            Self::UnknownDevice(_) => InputDeviceClass::Controller,
        }
    }

    pub fn device_style(&self, device: Option<&InputDevice>) -> InputDeviceStyle {
        match self {
            Self::Device(_) => device.map_or(InputDeviceStyle::Unknown, |device| device.device_style),
            _ => InputDeviceStyle::Unknown,
        }
    }

    pub(crate) fn is_valid(&self, controls: Option<&[InputControlType]>) -> bool {
        match self {
            Self::Device(control) => {
                target_is_standard(*control) || controls.is_some_and(|controls| controls.contains(control))
            }
            Self::Key(_) | Self::Mouse(_) => true,
            Self::UnknownDevice(own) => controls.is_none_or(|controls| controls.contains(&own.control)),
        }
    }

    pub fn get_value(&self, device: Option<&InputDevice>, input: &impl Input) -> f32 {
        match self {
            Self::Device(control) => device.map_or(0.0, |device| device.value_of(*control)),
            Self::Key(combo) if combo.is_pressed(input) => 1.0,
            Self::Key(_) => 0.0,
            Self::Mouse(control) => control.get_value(input),
            Self::UnknownDevice(own) => own.get_value(device),
        }
    }

    pub fn get_state(&self, device: Option<&InputDevice>, input: &impl Input) -> bool {
        match self {
            Self::Device(control) => {
                device.and_then(|device| device.get_control(*control)).is_some_and(|control| control.is_pressed())
            }
            Self::Key(combo) => combo.is_pressed(input),
            Self::Mouse(_) | Self::UnknownDevice(_) => is_not_zero(self.get_value(device, input)),
        }
    }

    pub fn hash_code(&self) -> i32 {
        match self {
            Self::Device(control) => *control as i32,
            Self::Key(combo) => combo.hash_code(),
            Self::Mouse(control) => *control as i32,
            Self::UnknownDevice(own) => own.hash_code(),
        }
    }

    pub(crate) fn save(&self, writer: &mut BindingWriter) {
        writer.write_number(self.binding_source_type() as i32);
        match self {
            Self::Device(control) => writer.write_number(*control as i32),
            Self::Key(combo) => combo.save(writer),
            Self::Mouse(control) => writer.write_number(*control as i32),
            Self::UnknownDevice(own) => own.save(writer),
        }
    }

    pub(crate) fn load(reader: &mut BindingReader) -> Result<Option<Self>, BindingsUnreadable> {
        const TYPES: [BindingSourceType; 5] = [
            BindingSourceType::None,
            BindingSourceType::DeviceBindingSource,
            BindingSourceType::KeyBindingSource,
            BindingSourceType::MouseBindingSource,
            BindingSourceType::UnknownDeviceBindingSource,
        ];
        Ok(match reader.read_one_of(&TYPES)? {
            BindingSourceType::None => None,
            BindingSourceType::DeviceBindingSource => Some(Self::Device(reader.read_control()?)),
            BindingSourceType::KeyBindingSource => Some(Self::Key(KeyCombo::load(reader)?)),
            BindingSourceType::MouseBindingSource => Some(Self::Mouse(reader.read_one_of(&Mouse::ALL)?)),
            BindingSourceType::UnknownDeviceBindingSource => {
                Some(Self::UnknownDevice(UnknownDeviceControl::load(reader)?))
            }
        })
    }
}
