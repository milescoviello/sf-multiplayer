use crate::{GamePadState, KeyCode, Native, UnityGyroAxisSource};

pub trait Input {
    fn realtime_since_startup(&self) -> f32;
    fn joystick_names(&self) -> Vec<String>;
    fn joystick_button(&self, joystick_id: usize, button: usize) -> bool;
    fn joystick_analog(&self, joystick_id: usize, analog: usize) -> f32;
    fn key(&self, key: KeyCode) -> bool;
    fn mouse_button(&self, button: usize) -> bool;
    fn axis_raw(&self, axis_name: &str) -> f32;
    fn game_pad_state(&self, player_index: usize) -> GamePadState;
    fn set_vibration(&self, player_index: usize, left_motor: f32, right_motor: f32);

    fn key_went_down(&self, _: KeyCode) -> bool {
        false
    }

    fn gyro(&self) -> UnityGyroAxisSource {
        UnityGyroAxisSource::default()
    }

    fn native(&self) -> Option<&dyn Native> {
        None
    }

    fn fixed_delta_time(&self) -> f32 {
        0.02
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tick {
    pub number: u64,
    pub realtime_since_startup: f32,
    pub invert_y_axis: bool,
}

impl Tick {
    pub(crate) fn up_and_down(&self, y: f32) -> (f32, f32) {
        let (plus, minus) = (crate::utility::mathf_max(0.0, y), crate::utility::mathf_max(0.0, -y));
        if self.invert_y_axis { (minus, plus) } else { (plus, minus) }
    }
}
