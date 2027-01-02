use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct SetScaleByRayCast;

impl Script for SetScaleByRayCast {
    fn moves_late(&self, own: usize) -> Option<usize> {
        Some(own)
    }

    fn late_update(&mut self, moment: &mut Moment) {
        let mut to = moment.local();
        to.scale.z = moment.distances_to_hit.get(&moment.node).copied().unwrap_or_default();
        moment.write(to);
    }
}
