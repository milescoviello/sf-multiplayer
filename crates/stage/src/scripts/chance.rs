use sf_maps::{Curve, evaluate};
use sf_physics::math::vec3;
use sf_physics::script::turn_turn;
use sf_physics::unity::{from_euler_degrees, stored_rotation};

use crate::level::{Happening, Moment};

const SWITCHED_ON: usize = 3;

pub fn vary(scale: f32, position: f32, rotation: f32, moment: &mut Moment) {
    let mut to = moment.local();
    to.scale *= moment.draw([1.0 - scale, 1.0 + scale]);
    let turn = from_euler_degrees([0.0, 0.0, moment.draw([-rotation, rotation])]);
    to.rotation = stored_rotation(turn_turn(to.rotation, turn));
    moment.write(to);
    let at = moment.position(moment.node);
    let (up, aside) = (moment.draw([-position, position]), moment.draw([-position, position]));
    moment.set_position(moment.node, vec3(at.x, at.y + up, at.z + aside));
}

pub fn resize(between: [f32; 2], curve: &Curve, moment: &mut Moment) {
    let mut to = moment.local();
    to.scale *= evaluate(curve, moment.draw(between));
    moment.write(to);
}

pub fn choose(nodes: &[sf_maps::NodeId], moment: &mut Moment) {
    for node in nodes {
        moment.set_active(*node as usize, false);
    }
    if moment.is_guest {
        return;
    }
    let chosen: Vec<usize> =
        (0..SWITCHED_ON).map(|_| (moment.draw([0.0, nodes.len() as f32]) as usize).min(nodes.len() - 1)).collect();
    for place in &chosen {
        moment.set_active(nodes[*place] as usize, true);
    }
    moment.happened.push(Happening::Choose { node: moment.node, chosen });
}
