use sf_maps::draw;
use sf_physics::math::{Vec3, vec3};

use crate::shots::{Bullet, Holder};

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

    pub(crate) fn update(bullet: &mut Bullet, holder: &Holder, seconds: f32) {
        if let Some(own) = bullet.gravity.as_mut().filter(|own| own.enabled) {
            own.force += seconds * own.amount;
            let fall = DOWN * own.force * seconds;
            bullet.stand_at(bullet.at + fall, holder);
        }
    }
}
