use sf_physics::math::vec3;

use super::Script;
use crate::level::Moment;

#[derive(Clone)]
pub struct Follower {
    pub node: usize,
    pub sets_local_place: bool,
    pub lowest: [f32; 2],
    pub highest: [f32; 2],
    pub multiplier: f32,
}

impl Script for Follower {
    fn late_update(&mut self, moment: &mut Moment) {
        let there = moment.position(self.node) * self.multiplier;
        if self.sets_local_place {
            let mut to = moment.local();
            to.position = there;
            moment.write(to);
        } else {
            moment.set_position(moment.node, there);
        }
        let is_capped = self.lowest.iter().any(|limit| limit.abs() > 0.0);
        if is_capped {
            let at = moment.position(moment.node);
            let ([low_z, low_y], [high_z, high_y]) = (self.lowest, self.highest);
            moment.set_position(moment.node, vec3(at.x, clamp(at.y, low_y, high_y), clamp(at.z, low_z, high_z)));
        }
    }
}

/// Unity's own clamp takes any two limits, also when the lower one is above the higher one.
pub fn clamp(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}
