use sf_maps::{Direction, Node, Part};
use sf_physics::Push;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{angle_degrees, cross, direction, length, turn_vector};

use crate::level::Moment;

const RIGHT: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

pub struct SteadyPush {
    pub direction: Direction,
    pub amount: f32,
}

impl SteadyPush {
    pub fn before_the_step(&self, moment: &mut Moment) {
        let Some(body) = moment.body() else { return };
        let axis = match self.direction {
            Direction::Right => RIGHT,
            Direction::Up => UP,
            Direction::Forward => FORWARD,
        };
        let own = &mut moment.stage.scene.bodies[body];
        own.shove(turn_vector(own.pose().rotation, axis) * self.amount, Push::Acceleration);
    }
}

pub struct TurnsIntoItsMotion;

impl TurnsIntoItsMotion {
    pub fn update(moment: &mut Moment) {
        const STRENGTH: f64 = 0.1_f32 as f64;
        let Some(body) = moment.body() else { return };
        let own = &mut moment.stage.scene.bodies[body];
        let (forward, velocity) = (turn_vector(own.pose().rotation, FORWARD), own.velocity);
        let strength = (f64::from(length(velocity)) * f64::from(moment.seconds) * STRENGTH) as f32;
        let turn = direction(cross(forward, velocity)) * angle_degrees(forward, velocity);
        own.twist(turn * strength, Push::Acceleration);
    }
}

pub struct Lift {
    force: f32,
}

impl Lift {
    pub fn of(node: &Node) -> Self {
        let own = node.parts.iter().find_map(|part| match part {
            Part::ConstantForce(force) => Some(force.force[1]),
            _ => None,
        });
        Self { force: own.unwrap_or_default() }
    }

    pub fn update(&self, moment: &mut Moment) {
        const WHEN_IT_FALLS: f32 = 0.75;
        let Some(body) = moment.body() else { return };
        let rises = moment.stage.scene.bodies[body].velocity.y > 0.0;
        let force = if rises { self.force } else { self.force * WHEN_IT_FALLS };
        moment.stage.set_constant_force(body, vec3(0.0, force, 0.0));
    }
}
