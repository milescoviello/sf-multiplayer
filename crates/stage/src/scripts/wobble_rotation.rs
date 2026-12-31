use serde::{Deserialize, Serialize};
use sf_physics::math::Quat;
use sf_physics::script::lerp;
use sf_physics::unity::{euler_degrees, from_euler_degrees, stored_rotation};

use super::Script;
use crate::moment::Moment;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WobbleRotation {
    pub part: usize,
    pub rotation_amount: f32,
    pub save_start_value: bool,
    pub speed: f32,
    pub start_value: f32,
    pub used_value: f32,
}

impl WobbleRotation {
    #[must_use]
    pub fn starting_from(self, at_rest: Quat) -> Self {
        let start_value = if self.save_start_value { euler_degrees(at_rest).x } else { 0.0 };
        Self { start_value, ..self }
    }

    pub fn update(&mut self, current_value: f32, seconds: f32) {
        self.used_value =
            if self.speed == 0.0 { current_value } else { lerp(self.used_value, current_value, self.speed * seconds) };
    }

    pub fn local_rotation(&self) -> Quat {
        let turned = f64::from(self.rotation_amount) * f64::from(self.used_value);
        from_euler_degrees([(turned + f64::from(self.start_value)) as f32, 0.0, 0.0])
    }
}

#[derive(Clone)]
pub(super) struct WobbleRotationOfAMap {
    pub rotation: WobbleRotation,
    pub wobble: usize,
}

impl Script for WobbleRotationOfAMap {
    fn update(&mut self, moment: &mut Moment) {
        let current_value = moment.wobbles.get(&self.wobble).copied().unwrap_or_default();
        self.rotation.update(current_value, moment.seconds);
        let mut to = moment.local();
        to.rotation = stored_rotation(self.rotation.local_rotation());
        moment.write(to);
    }
}

#[cfg(test)]
mod tests {
    use super::WobbleRotation;

    #[test]
    fn a_wing_turns_a_share_of_the_way_to_its_wobble_each_frame() {
        let mut wing = WobbleRotation { rotation_amount: 40.0, speed: 15.0, start_value: 10.0, ..Default::default() };
        wing.update(1.0, 0.02);
        assert!((wing.used_value - 0.3).abs() < 1e-6);
        assert!((wing.local_rotation().x - 11_f32.to_radians().sin()).abs() < 1e-6);
        wing.speed = 0.0;
        wing.update(1.0, 0.02);
        assert_eq!(wing.used_value, 1.0);
    }
}
