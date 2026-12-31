use sf_maps::Part;

use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct AddShake {
    pub place: usize,
}

impl Script for AddShake {
    fn update(&mut self, moment: &mut Moment) {
        if let Part::ShakesTheCamera(own) = &mut moment.tree.nodes[moment.node].parts[self.place] {
            own.after_seconds -= moment.seconds;
        }
    }
}
