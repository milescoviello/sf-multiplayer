use sf_maps::draw;
use sf_physics::math::{Vec3, vec3};

use crate::shots::Holder;

const DOWN: Vec3 = vec3(0.0, -1.0, 0.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gravity {
    pub(crate) amount: f32,
    pub(crate) force: f32,
    pub(crate) enabled: bool,
}

impl Gravity {
    pub(crate) fn new(own: draw::Gravity) -> Self {
        Self { amount: own.amount, force: own.force, enabled: true }
    }

    pub(crate) fn update(&mut self, position: &mut Vec3, holder: &Holder, seconds: f32) {
        if self.enabled {
            self.force += seconds * self.amount;
            *position = holder.moved(*position + DOWN * self.force * seconds);
        }
    }
}
