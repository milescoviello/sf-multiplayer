use sf_physics::math::Vec3;
use sf_physics::script::length;

use crate::utility::move_towards;
use crate::{InputError, InputManager, OneAxisInputControl, Tick, TwoAxisInputControl};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Button {
    pub up: Option<usize>,
    pub down: Option<usize>,
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub alpha: f32,
}

impl Button {
    pub fn update(&mut self, has_focus: bool, delta_time: f32) {
        const PER_SECOND: f32 = 3.0;
        self.alpha = move_towards(self.alpha, if has_focus { 1.0 } else { 0.5 }, delta_time * PER_SECOND);
    }
}

pub fn follow_the_focus(position: Vec3, focused_button: Vec3, delta_time: f32) -> Vec3 {
    const PER_SECOND: f32 = 10.0;
    let most = delta_time * PER_SECOND;
    let way = focused_button - position;
    let distance = length(way);
    if distance <= most || distance == 0.0 {
        return focused_button;
    }
    position + way.map(|part| part / distance) * most
}

#[derive(Clone, Debug)]
pub struct ButtonManager {
    pub focused_button: usize,
    filtered_direction: TwoAxisInputControl,
}

impl ButtonManager {
    pub fn awake(focused_button: usize) -> Self {
        let mut filtered_direction = TwoAxisInputControl::default();
        filtered_direction.set_state_threshold(0.5);
        Self { focused_button, filtered_direction }
    }

    pub fn update(
        &mut self,
        buttons: &[Button],
        manager: &InputManager,
        tick: Tick,
    ) -> Result<Option<&'static str>, InputError> {
        let nothing = TwoAxisInputControl::default();
        let direction = manager.active_device().map_or(&nothing, |device| device.direction());
        self.filtered_direction.filter(direction, tick)?;
        let log = self.filtered_direction.left.was_repeated().then_some("!!!");
        let pressed = |stick: &TwoAxisInputControl| {
            [&stick.up, &stick.down, &stick.left, &stick.right].map(OneAxisInputControl::was_pressed)
        };
        for way in (0..4).filter(|way| pressed(&self.filtered_direction)[*way]).collect::<Vec<_>>() {
            let button = buttons[self.focused_button];
            self.move_focus_to([button.up, button.down, button.left, button.right][way]);
        }
        Ok(log)
    }

    fn move_focus_to(&mut self, new_focused_button: Option<usize>) {
        self.focused_button = new_focused_button.unwrap_or(self.focused_button);
    }
}
