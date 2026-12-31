use crate::utility::{absolute_is_over_threshold, target_is_standard};
use crate::{
    BindingListenOptions, BindingSource, DeviceId, Input, InputControlType, InputDevice, InputManager, KeyCombo, Mouse,
    UnknownDeviceControl,
};

const PRESSED: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default)]
enum DetectPhase<T> {
    #[default]
    InitialRelease,
    ControlPress,
    ControlRelease(T),
}

impl<T: Copy> DetectPhase<T> {
    fn listen(&mut self, is_pressed: impl Fn(T) -> bool, listen_for_control: impl FnOnce() -> Option<T>) -> Option<T> {
        if let Self::ControlRelease(found) = *self
            && !is_pressed(found)
        {
            return Some(found);
        }
        match (listen_for_control(), &self) {
            (Some(found), Self::ControlPress) => *self = Self::ControlRelease(found),
            (None, Self::InitialRelease) => *self = Self::ControlPress,
            _ => {}
        }
        None
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct UnknownDeviceBindingSourceListener {
    detect_phase: DetectPhase<UnknownDeviceControl>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BindingSourceListeners {
    device: DetectPhase<InputControlType>,
    unknown_device: UnknownDeviceBindingSourceListener,
    key: DetectPhase<KeyCombo>,
    mouse: DetectPhase<Mouse>,
}

impl BindingSourceListeners {
    pub fn listen(
        &mut self,
        options: &BindingListenOptions,
        device: Option<DeviceId>,
        manager: &mut InputManager,
        input: &impl Input,
    ) -> Option<BindingSource> {
        self.listen_to_a_device(options, device, manager)
            .or_else(|| self.listen_to_an_unknown_device(options, device, manager, input))
            .or_else(|| self.listen_to_the_keys(options, input))
            .or_else(|| self.listen_to_the_mouse(options, input))
    }

    fn listen_to_a_device(
        &mut self,
        options: &BindingListenOptions,
        device: Option<DeviceId>,
        manager: &InputManager,
    ) -> Option<BindingSource> {
        let device = device.and_then(|id| manager.device(id));
        if !options.include_controllers || device.is_some_and(|device| !device.is_known) {
            return None;
        }
        let is_over = |value| absolute_is_over_threshold(value, PRESSED);
        let mut controls = device.into_iter().flat_map(InputDevice::controls);
        let is_listened_to = |target| {
            if options.include_non_standard_controls {
                target != InputControlType::Command
            } else {
                target_is_standard(target)
            }
        };
        let found = self.device.listen(
            |target| is_over(device.map_or(0.0, |device| device.value_of(target))),
            || {
                let pressed = controls.find(|control| is_over(control.value()) && is_listened_to(control.target));
                pressed.map(|control| control.target)
            },
        )?;
        self.device = DetectPhase::default();
        Some(BindingSource::Device(found))
    }

    fn listen_to_an_unknown_device(
        &mut self,
        options: &BindingListenOptions,
        device: Option<DeviceId>,
        manager: &mut InputManager,
        input: &impl Input,
    ) -> Option<BindingSource> {
        let id = device?;
        let device = manager.device(id).filter(|device| !device.is_known)?;
        if !options.include_unknown_controllers {
            return None;
        }
        let is_still_pressed = match self.unknown_device.detect_phase {
            DetectPhase::ControlRelease(found) => absolute_is_over_threshold(found.get_value(Some(device)), PRESSED),
            _ => false,
        };
        let found =
            self.unknown_device.detect_phase.listen(|_| is_still_pressed, || manager.get_first_pressed(id, input))?;
        self.reset_unknown_device(manager, input);
        Some(BindingSource::UnknownDevice(found))
    }

    fn listen_to_the_keys(&mut self, options: &BindingListenOptions, input: &impl Input) -> Option<BindingSource> {
        if !options.include_keys {
            return None;
        }
        let detect = || {
            let combo = KeyCombo::detect(options.include_modifiers_as_first_class_keys, input);
            (combo.include_count() > 0).then_some(combo)
        };
        let found = self.key.listen(|combo| combo.is_pressed(input), detect)?;
        self.key = DetectPhase::default();
        Some(BindingSource::Key(found))
    }

    fn listen_to_the_mouse(&mut self, options: &BindingListenOptions, input: &impl Input) -> Option<BindingSource> {
        if !options.include_mouse_buttons {
            return None;
        }
        let pressed = || Mouse::ALL.into_iter().find(|mouse| mouse.button_is_pressed(input));
        let found = self.mouse.listen(|mouse| mouse.button_is_pressed(input), pressed)?;
        self.mouse = DetectPhase::default();
        Some(BindingSource::Mouse(found))
    }

    fn reset_unknown_device(&mut self, manager: &mut InputManager, input: &impl Input) {
        self.unknown_device = UnknownDeviceBindingSourceListener::default();
        manager.take_snapshot_on_unknown_devices(input);
    }

    pub fn reset(&mut self, manager: &mut InputManager, input: &impl Input) {
        *self = Self::default();
        self.reset_unknown_device(manager, input);
    }
}
