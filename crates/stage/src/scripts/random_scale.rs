use sf_maps::{Curve, evaluate};

use crate::moment::Moment;

pub struct RandomScale;

impl RandomScale {
    pub fn awake(curve: &Curve, moment: &mut Moment) {
        let mut to = moment.local();
        to.scale *= evaluate(curve, moment.drawn_when_awake());
        moment.write(to);
    }
}
