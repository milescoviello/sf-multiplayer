use sf_physics::Push;
use sf_physics::math::vec3;

use crate::level::Moment;

pub struct FallingRock;

impl FallingRock {
    pub fn fall(moment: &mut Moment) {
        moment.switch_colliders(false);
        let Some(rig) = moment.body() else { return };
        let (torque, force) = (moment.draw_whole([-2, 2]), moment.draw([2.0, 3.0]));
        let rig = &mut moment.stage.scene.bodies[rig];
        rig.is_kinematic = false;
        rig.sleep.disturb();
        rig.twist(vec3(torque, 0.0, 0.0), Push::Velocity);
        rig.shove(vec3(0.0, force, 0.0), Push::Velocity);
    }
}
