use sf_physics::math::Vec3;
use sf_physics::script::{distance, turn_vector};

use super::Script;
use crate::level::Moment;

const FARTHEST: f32 = 50.0;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone)]
pub struct Sight {
    pub layers: u32,
    pub carries: Option<usize>,
}

impl Script for Sight {
    fn late_update(&mut self, moment: &mut Moment) {
        let own = moment.object().place();
        let along = turn_vector(own.rotation, FORWARD);
        let is_seen = |layer: u8| self.layers >> (layer % 32) & 1 == 1;
        let seen = moment.stage.scene.nearest_on_a_ray(own.position, along, FARTHEST, |shape| is_seen(shape.layer));
        let reach = seen.map_or(FARTHEST, |(_, hit)| distance(own.position, hit.point));
        let mut to = moment.local();
        to.scale.z = reach;
        moment.write(to);
        if let Some(carried) = self.carries {
            moment.set_position(carried, own.position + along * reach);
        }
    }
}
