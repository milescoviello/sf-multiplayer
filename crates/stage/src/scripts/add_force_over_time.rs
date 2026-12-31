use sf_maps::Direction;
use sf_physics::Push;
use sf_physics::script::turn_vector;

use super::{FORWARD, RIGHT, Script, UP};
use crate::moment::Moment;

#[derive(Clone)]
pub struct AddForceOverTime {
    pub direction: Direction,
    pub amount: f32,
}

impl Script for AddForceOverTime {
    fn fixed_update(&mut self, moment: &mut Moment) {
        let Some(rig) = moment.body() else { return };
        let axis = match self.direction {
            Direction::Right => RIGHT,
            Direction::Up => UP,
            Direction::Forward => FORWARD,
        };
        let along = turn_vector(moment.object().place().rotation, axis);
        moment.stage.scene.bodies[rig].shove(along * self.amount, Push::Acceleration);
    }
}
