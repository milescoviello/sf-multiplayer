use super::{Gui, Look, Spin, buttons, first_color};
use crate::test_input_manager::vector_to_string;
use crate::{Color, InputDevice, InputManager, Rect};

#[derive(Clone, Copy, Debug, Default)]
pub struct CubeController;

impl CubeController {
    pub fn update(self, manager: &mut InputManager, delta_time: f32) -> Look {
        let active = manager.active_device().map(|device| device.id);
        if let Some(touch_manager) = manager.touch_manager_mut()
            && active.is_some()
            && active != touch_manager.device()
        {
            touch_manager.set_controls_enabled(false);
        }
        let device = manager.active_device();
        Look { spin: Some(Spin::after(delta_time, device)), color: Self::get_color_from_action_buttons(device) }
    }

    fn get_color_from_action_buttons(device: Option<&InputDevice>) -> Color {
        first_color(buttons(device, |button| button.is_pressed()))
    }

    pub fn on_gui(self, manager: &InputManager, gui: &mut impl Gui) {
        const NEXT: f32 = 20.0;
        let touches = manager.touch_manager().map_or(&[][..], |own| own.touches());
        let mut top = 10.0;
        for (index, touch) in touches.iter().enumerate() {
            let touch = touch.borrow();
            let (finger, phase, position) = (touch.finger_id, touch.phase, vector_to_string(touch.position));
            let text = format!("{index}: fingerId = {finger}, phase = {phase:?}, position = {position}");
            gui.label(Rect { x: 10.0, y: top, width: 500.0, height: top + 15.0 }, &text);
            top += NEXT;
        }
    }
}
