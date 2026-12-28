use sf_maps::{Accepts, Call};
use sf_physics::Push;
use sf_physics::math::vec3;

use super::{Script, Touch};
use crate::level::Moment;

#[derive(Clone)]
pub struct WhenTouched {
    pub calls: Vec<Call>,
    pub ignores_for_seconds: f32,
    pub accepts: Accepts,
    pub is_done: bool,
}

impl Script for WhenTouched {
    fn update(&mut self, moment: &mut Moment) {
        self.ignores_for_seconds -= moment.seconds;
    }

    fn touched(&mut self, moment: &mut Moment, touch: &Touch) {
        let by_a_person = touch.by_a_person(moment).is_some();
        let counts = match self.accepts {
            Accepts::Any => true,
            Accepts::Player => by_a_person,
            Accepts::NonPlayer => !by_a_person,
        };
        if !touch.is_new || self.is_done || self.ignores_for_seconds > 0.0 || !counts {
            return;
        }
        self.is_done = true;
        moment.asked.extend(self.calls.iter().cloned());
    }
}

pub fn fall(moment: &mut Moment) {
    moment.switch_colliders(false);
    let Some(body) = moment.body() else { return };
    let (turn, lift) = (moment.draw([-2.0, 2.0]).floor(), moment.draw([2.0, 3.0]));
    let own = &mut moment.stage.scene.bodies[body];
    own.is_kinematic = false;
    own.sleep.disturb();
    own.twist(vec3(turn, 0.0, 0.0), Push::Velocity);
    own.shove(vec3(0.0, lift, 0.0), Push::Velocity);
}
