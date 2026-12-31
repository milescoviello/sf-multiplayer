use sf_physics::script::{distance, turn_vector};

use super::{FORWARD, Script};
use crate::moment::Moment;

#[derive(Clone)]
pub struct RayCast {
    pub mask: u32,
}

impl Script for RayCast {
    fn late_update(&mut self, moment: &mut Moment) {
        const LENGTH: f32 = 50.0;
        let own = moment.object().place();
        let forward = turn_vector(own.rotation, FORWARD);
        let is_seen = |layer: u8| self.mask >> (layer % 32) & 1 == 1;
        let hit = moment.stage.scene.nearest_on_a_ray(own.position, forward, LENGTH, |shape| is_seen(shape.layer));
        let distance_to_hit = hit.map_or(LENGTH, |(_, hit)| distance(own.position, hit.point));
        moment.distances_to_hit.insert(moment.node, distance_to_hit);
    }
}
