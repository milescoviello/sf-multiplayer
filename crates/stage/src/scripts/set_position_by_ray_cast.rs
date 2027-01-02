use sf_physics::script::turn_vector;

use super::{FORWARD, Script};
use crate::moment::Moment;

#[derive(Clone)]
pub struct SetPositionByRayCast {
    pub target: usize,
}

impl Script for SetPositionByRayCast {
    fn moves_late(&self, _: usize) -> Option<usize> {
        Some(self.target)
    }

    fn late_update(&mut self, moment: &mut Moment) {
        let Some(distance_to_hit) = moment.distances_to_hit.get(&moment.node).copied() else { return };
        let own = moment.object().place();
        moment.set_position(self.target, own.position + turn_vector(own.rotation, FORWARD) * distance_to_hit);
    }
}
