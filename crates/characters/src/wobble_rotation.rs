use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{CharacterPart, Result};
use sf_physics::math::Quat;
use sf_physics::script::lerp;
use sf_physics::unity::{euler_degrees, from_euler_degrees};

use crate::FromScript;
use crate::wobble::Wobble;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WobbleRotation {
    pub part: usize,
    pub rotation_amount: f32,
    pub save_start_value: bool,
    pub speed: f32,
    pub(crate) start_value: f32,
    pub(crate) used_value: f32,
}

impl FromScript for WobbleRotation {
    const SCRIPT: &'static str = "WobbleRotation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            rotation_amount: values.number("rotationAmount")?,
            save_start_value: values.flag("saveStartValue")?,
            speed: values.number("speed")?,
            ..Self::default()
        })
    }
}

impl WobbleRotation {
    pub(crate) fn start(self, part: usize, own: &CharacterPart) -> Self {
        let [x, y, z, w] = own.rotation;
        Self { part, ..self.starting_from(Quat { x, y, z, w }) }
    }

    pub(crate) fn starting_from(self, at_rest: Quat) -> Self {
        let start_value = if self.save_start_value { euler_degrees(at_rest).x } else { 0.0 };
        Self { start_value, ..self }
    }

    pub(crate) fn update(&mut self, wobble: &Wobble, seconds: f32) {
        self.used_value = if self.speed == 0.0 {
            wobble.current_value
        } else {
            lerp(self.used_value, wobble.current_value, self.speed * seconds)
        };
    }

    pub fn local_rotation(&self) -> Quat {
        let turned = f64::from(self.rotation_amount) * f64::from(self.used_value);
        from_euler_degrees([(turned + f64::from(self.start_value)) as f32, 0.0, 0.0])
    }
}

#[cfg(test)]
mod tests {
    use super::WobbleRotation;
    use crate::wobble::Wobble;

    #[test]
    fn a_wing_turns_a_share_of_the_way_to_its_wobble_each_frame() {
        let wobble = Wobble { current_value: 1.0, ..Wobble::default() };
        let mut wing = WobbleRotation { rotation_amount: 40.0, speed: 15.0, start_value: 10.0, ..Default::default() };
        wing.update(&wobble, 0.02);
        assert!((wing.used_value - 0.3).abs() < 1e-6);
        assert!((wing.local_rotation().x - 11_f32.to_radians().sin()).abs() < 1e-6);
        wing.speed = 0.0;
        wing.update(&wobble, 0.02);
        assert_eq!(wing.used_value, 1.0);
    }
}
