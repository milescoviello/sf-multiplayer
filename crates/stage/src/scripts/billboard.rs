use sf_physics::math::{Transform, Vec3};
use sf_physics::unity::{Local, Object, look_along};

use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct Billboard;

impl Script for Billboard {
    fn late_update(&mut self, moment: &mut Moment) {
        const LEFT: Vec3 = Vec3 { x: -1.0, y: 0.0, z: 0.0 };
        let own = moment.local();
        let parent = moment.own().parent.map_or_else(Object::world, |parent| moment.object_of(parent as usize));
        let turned = Transform { rotation: look_along(LEFT), ..moment.object().place() };
        moment.write(Local { rotation: parent.local(&turned, own.scale).rotation, ..own });
    }
}
