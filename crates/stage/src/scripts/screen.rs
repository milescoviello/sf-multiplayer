use sf_physics::math::Vec3;
use sf_physics::script::turn_vector;

use super::Script;
use crate::level::Moment;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone)]
pub struct HiddenBelow {
    pub layer: u8,
}

impl Script for HiddenBelow {
    fn update(&mut self, moment: &mut Moment) {
        const PASSED_BY_PLAYERS: u8 = 24;
        const BOTTOM: f32 = -11.0;
        let is_below = moment.position(moment.node).y < BOTTOM;
        moment.set_layer(if is_below { PASSED_BY_PLAYERS } else { self.layer });
    }
}

#[derive(Clone, Default)]
pub struct GoneOffScreen {
    age: f32,
}

impl Script for GoneOffScreen {
    fn update(&mut self, moment: &mut Moment) {
        const STAYS_FOR_SECONDS: f32 = 3.0;
        const SIDE: f32 = 19.0;
        const BOTTOM: f32 = -11.5;
        self.age += moment.seconds;
        let at = moment.position(moment.node);
        if self.age >= STAYS_FOR_SECONDS && (at.z.abs() > SIDE || at.y < BOTTOM) {
            moment.destroy(moment.node);
        }
    }
}

#[derive(Clone)]
pub struct SteadyMove {
    pub speed: f32,
}

impl Script for SteadyMove {
    fn update(&mut self, moment: &mut Moment) {
        let own = moment.object().place();
        let forward = turn_vector(own.rotation, FORWARD);
        moment.set_position(moment.node, own.position + forward * (moment.seconds * self.speed));
    }
}
