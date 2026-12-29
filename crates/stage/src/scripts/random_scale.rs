use sf_maps::{Curve, evaluate};

use crate::level::Moment;

pub struct RandomScale;

impl RandomScale {
    pub fn awake(between: [f32; 2], curve: &Curve, moment: &mut Moment) {
        let mut to = moment.local();
        to.scale *= evaluate(curve, moment.draw(between));
        moment.write(to);
    }
}
