use sf_physics::Push;
use sf_physics::script::turn_vector;

use super::FORWARD;
use crate::moment::Moment;

pub struct AddForceToAllRigidbodyChildren;

impl AddForceToAllRigidbodyChildren {
    pub fn start(force: f32, self_forward: bool, moment: &mut Moment) {
        for node in moment.below(moment.node) {
            let Some(rigidbody) = moment.stage_body(node) else { continue };
            let pushing = if self_forward { node } else { moment.node };
            let forward = turn_vector(moment.object_of(pushing).place().rotation, FORWARD);
            moment.stage.scene.bodies[rigidbody].shove(forward * force, Push::Velocity);
        }
    }
}
