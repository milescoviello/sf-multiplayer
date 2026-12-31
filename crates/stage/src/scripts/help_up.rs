use sf_maps::Part;
use sf_physics::math::vec3;

use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct HelpUp {
    force_amount: Option<f32>,
}

impl HelpUp {
    pub fn start(moment: &Moment) -> Self {
        let force_amount = moment.own().parts.iter().find_map(|part| match part {
            Part::ConstantForce(force) => Some(force.force[1]),
            _ => None,
        });
        Self { force_amount }
    }
}

impl Script for HelpUp {
    fn update(&mut self, moment: &mut Moment) {
        let (Some(rig), Some(force_amount)) = (moment.body(), self.force_amount) else { return };
        let rises = moment.stage.scene.bodies[rig].velocity.y > 0.0;
        moment.set_constant_force(vec3(0.0, if rises { force_amount } else { force_amount * 0.75 }, 0.0));
    }
}
