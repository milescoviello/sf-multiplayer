use sf_maps::{Direction, Node, Part};
use sf_physics::Push;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{angle_degrees, cross, direction, length, turn_vector};

use super::Script;
use crate::level::Moment;

const RIGHT: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone)]
pub struct SteadyPush {
    pub direction: Direction,
    pub amount: f32,
}

impl Script for SteadyPush {
    fn before_the_step(&mut self, moment: &mut Moment) {
        let Some(body) = moment.body() else { return };
        let axis = match self.direction {
            Direction::Right => RIGHT,
            Direction::Up => UP,
            Direction::Forward => FORWARD,
        };
        let along = turn_vector(moment.object().place().rotation, axis);
        moment.stage.scene.bodies[body].shove(along * self.amount, Push::Acceleration);
    }
}

pub fn twist_into_the_motion(forward: Vec3, velocity: Vec3, seconds: f32) -> Vec3 {
    const STRENGTH: f64 = 0.1_f32 as f64;
    let strength = (f64::from(length(velocity)) * f64::from(seconds) * STRENGTH) as f32;
    direction(cross(forward, velocity)) * angle_degrees(forward, velocity) * strength
}

#[derive(Clone)]
pub struct TurnsIntoItsMotion;

impl Script for TurnsIntoItsMotion {
    fn update(&mut self, moment: &mut Moment) {
        let Some(body) = moment.body() else { return };
        let forward = turn_vector(moment.object().place().rotation, FORWARD);
        let own = &mut moment.stage.scene.bodies[body];
        own.twist(twist_into_the_motion(forward, own.velocity, moment.seconds), Push::Acceleration);
    }
}

#[derive(Clone)]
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
}

impl Script for Lift {
    fn update(&mut self, moment: &mut Moment) {
        const WHEN_IT_FALLS: f32 = 0.75;
        let Some(body) = moment.body() else { return };
        let rises = moment.stage.scene.bodies[body].velocity.y > 0.0;
        let force = if rises { self.force } else { self.force * WHEN_IT_FALLS };
        moment.set_constant_force(vec3(0.0, force, 0.0));
    }
}

pub fn launch(velocity: f32, whole_tree: bool, own_forward: bool, moment: &mut Moment) {
    let shared = turn_vector(moment.object().place().rotation, FORWARD);
    let nodes = if whole_tree { moment.below(moment.node) } else { vec![moment.node] };
    for node in nodes {
        let Some(body) = moment.stage_body(node) else { continue };
        let forward = if own_forward { turn_vector(moment.object_of(node).place().rotation, FORWARD) } else { shared };
        moment.stage.scene.bodies[body].shove(forward * velocity, Push::Velocity);
    }
}
