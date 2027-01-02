use sf_physics::math::vec3;
use sf_physics::script::clamp;

use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct FollowTransform {
    pub target: usize,
    pub local: bool,
    pub cap: [f32; 2],
    pub cap_top: [f32; 2],
    pub multiplier: f32,
}

impl Script for FollowTransform {
    fn moves_late(&self, own: usize) -> Option<usize> {
        Some(own)
    }

    fn late_update(&mut self, moment: &mut Moment) {
        let there = moment.position(self.target) * self.multiplier;
        if self.local {
            let mut to = moment.local();
            to.position = there;
            moment.write(to);
        } else {
            moment.set_position(moment.node, there);
        }
        if self.cap.iter().any(|limit| limit.abs() > 0.0) {
            let at = moment.position(moment.node);
            let ([low_z, low_y], [high_z, high_y]) = (self.cap, self.cap_top);
            moment.set_position(moment.node, vec3(at.x, clamp(at.y, low_y, high_y), clamp(at.z, low_z, high_z)));
        }
    }
}
