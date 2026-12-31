use sf_physics::math::vec3;
use sf_physics::script::turn_turn;
use sf_physics::unity::{from_euler_degrees, stored_rotation};

use crate::moment::Moment;

pub struct RandomVariation;

impl RandomVariation {
    pub fn start([scale_range, position_range, rotation_range]: [f32; 3], moment: &mut Moment) {
        let grown = moment.draw([1.0 - scale_range, 1.0 + scale_range]);
        moment.set_scale(moment.node, moment.local().scale * grown);
        let mut to = moment.local();
        let turn = from_euler_degrees([0.0, 0.0, moment.draw([-rotation_range, rotation_range])]);
        to.rotation = stored_rotation(turn_turn(to.rotation, turn));
        moment.write(to);
        let at = moment.position(moment.node);
        let y = at.y + moment.draw([-position_range, position_range]);
        let z = at.z + moment.draw([-position_range, position_range]);
        moment.set_position(moment.node, vec3(at.x, y, z));
    }
}
