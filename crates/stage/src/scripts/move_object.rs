use sf_physics::script::turn_vector;

use super::{FORWARD, Script};
use crate::moment::Moment;

#[derive(Clone)]
pub struct MoveObject {
    pub speed: f32,
}

impl Script for MoveObject {
    fn update(&mut self, moment: &mut Moment) {
        let own = moment.object().place();
        let forward = turn_vector(own.rotation, FORWARD);
        moment.set_position(moment.node, own.position + forward * (moment.seconds * self.speed));
    }
}
