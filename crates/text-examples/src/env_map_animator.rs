use sf_physics::math::Vec3;

use crate::engine::{Engine, Wait};
use crate::letters::ONE;
use crate::matrix::Matrix;

#[derive(Clone, Copy, Debug, Default)]
pub struct EnvMapAnimator {
    pub rotation_speeds: Vec3,
}

impl EnvMapAnimator {
    pub fn go_on(&self, environment: &mut Matrix, engine: &impl Engine) -> Wait {
        let turn = engine.turned_by_degrees(self.rotation_speeds * engine.time());
        *environment = Matrix::trs(Vec3::ZERO, turn, ONE);
        Wait::Frame
    }
}
