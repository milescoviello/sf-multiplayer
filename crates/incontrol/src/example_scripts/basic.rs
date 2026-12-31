use super::{GREEN, Look, RED, Spin, WHITE, half_way, value_of};
use crate::{InputControlType, InputManager};

#[derive(Clone, Copy, Debug, Default)]
pub struct BasicExample;

impl BasicExample {
    pub fn update(self, manager: &InputManager, delta_time: f32) -> Look {
        let device = manager.active_device();
        let [x, y] = [InputControlType::LeftStickX, InputControlType::LeftStickY].map(|axis| value_of(device, axis));
        let is_pressed =
            |button| device.and_then(|device| device.get_control(button)).is_some_and(|own| own.is_pressed());
        let a = if is_pressed(InputControlType::Action1) { RED } else { WHITE };
        let b = if is_pressed(InputControlType::Action2) { GREEN } else { WHITE };
        Look { spin: Some(Spin::new(delta_time, x, y)), color: half_way(a, b) }
    }
}
