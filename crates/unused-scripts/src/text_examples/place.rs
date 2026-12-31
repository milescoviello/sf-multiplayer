use sf_physics::math::{Quat, Vec3};
use sf_physics::unity::stored_rotation;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Default for Place {
    fn default() -> Self {
        Self::at(Vec3::ZERO)
    }
}

impl Place {
    pub fn at(position: Vec3) -> Self {
        Self { position, rotation: Quat::IDENTITY }
    }

    pub fn turn_to(&mut self, rotation: Quat) {
        self.rotation = stored_rotation(rotation);
    }
}
