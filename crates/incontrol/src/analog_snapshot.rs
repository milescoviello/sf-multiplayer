use crate::utility::{apply_snapping, mathf_max, mathf_min};
use crate::{InputControlType, InputRange, UnknownDeviceControl};

pub(crate) trait RawControls {
    fn num_unknown_buttons(&self) -> usize;
    fn num_unknown_analogs(&self) -> usize;
    fn read_raw_button_state(&self, index: usize) -> bool;
    fn read_raw_analog_value(&self, index: usize) -> f32;
}

#[derive(Clone, Copy, Debug, Default)]
struct AnalogSnapshotEntry {
    value: f32,
    max_value: f32,
    min_value: f32,
}

impl AnalogSnapshotEntry {
    fn track(&mut self, value: f32) -> Option<InputRange> {
        let mut moved = value - self.value;
        self.track_min_max_value(value);
        if moved > 0.1 {
            moved = self.max_value - self.value;
        }
        if moved < -0.1 {
            moved = self.min_value - self.value;
        }
        if moved > 1.9 {
            Some(InputRange::MINUS_ONE_TO_ONE)
        } else if moved < -0.9 {
            Some(InputRange::ZERO_TO_MINUS_ONE)
        } else {
            (moved > 0.9).then_some(InputRange::ZERO_TO_ONE)
        }
    }

    fn track_min_max_value(&mut self, current_value: f32) {
        self.max_value = mathf_max(self.max_value, current_value);
        self.min_value = mathf_min(self.min_value, current_value);
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AnalogSnapshot(Option<Vec<AnalogSnapshotEntry>>);

impl AnalogSnapshot {
    pub fn take_snapshot(&mut self, controls: &impl RawControls) {
        let entries =
            self.0.get_or_insert_with(|| vec![AnalogSnapshotEntry::default(); controls.num_unknown_analogs()]);
        for (analog, entry) in entries.iter_mut().enumerate() {
            entry.value = apply_snapping(controls.read_raw_analog_value(analog), 0.5);
        }
    }

    pub fn get_first_pressed_analog(&mut self, controls: &impl RawControls) -> Option<UnknownDeviceControl> {
        let analogs = InputControlType::numbered(InputControlType::Analog0, controls.num_unknown_analogs());
        self.0.as_mut()?.iter_mut().zip(analogs).enumerate().find_map(|(analog, (entry, control))| {
            let source_range = entry.track(apply_snapping(controls.read_raw_analog_value(analog), 0.5))?;
            Some(UnknownDeviceControl { control, source_range })
        })
    }
}

pub(crate) fn get_first_pressed_button(controls: &impl RawControls) -> Option<UnknownDeviceControl> {
    let buttons = InputControlType::numbered(InputControlType::Button0, controls.num_unknown_buttons());
    let (_, control) = buttons.enumerate().find(|(button, _)| controls.read_raw_button_state(*button))?;
    Some(UnknownDeviceControl { control, source_range: InputRange::ZERO_TO_ONE })
}
