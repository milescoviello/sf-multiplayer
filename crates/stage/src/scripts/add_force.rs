use sf_physics::Push;
use sf_physics::script::turn_vector;

use super::FORWARD;
use crate::moment::Moment;

pub struct AddForce;

impl AddForce {
    pub fn start(force: f32, moment: &mut Moment) {
        let forward = turn_vector(moment.object().place().rotation, FORWARD);
        if let Some(rig) = moment.body() {
            moment.stage.scene.bodies[rig].shove(forward * force, Push::Velocity);
        }
    }
}
