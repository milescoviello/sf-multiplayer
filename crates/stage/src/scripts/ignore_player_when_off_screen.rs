use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct IgnorePlayerWhenOffScreen {
    layer: u8,
}

impl IgnorePlayerWhenOffScreen {
    pub fn start(moment: &Moment) -> Self {
        Self { layer: moment.own().layer }
    }
}

impl Script for IgnorePlayerWhenOffScreen {
    fn update(&mut self, moment: &mut Moment) {
        let is_below = moment.position(moment.node).y < -11.0;
        moment.set_layer(if is_below { 24 } else { self.layer });
    }
}
