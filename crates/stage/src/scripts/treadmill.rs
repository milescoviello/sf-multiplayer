use sf_physics::math::{Transform, Vec3};
use sf_physics::script::turn_vector;
use sf_physics::{BodyId, Push};

use super::{Script, Touch};
use crate::level::Moment;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const CARRIES_ON_FOR_SECONDS: f32 = 0.3;

#[derive(Clone, Default)]
pub struct Treadmill {
    people: Vec<(usize, f32)>,
}

impl Treadmill {
    fn way(moment: &Moment, at: Vec3) -> f32 {
        if moment.object().inverse_point(at).y < 0.0 { -1.0 } else { 1.0 }
    }

    fn push(moment: &mut Moment, body: BodyId, way: f32) {
        let forward = turn_vector(moment.object().place().rotation, FORWARD);
        let own = &mut moment.stage.scene.bodies[body];
        let force = forward * moment.seconds * 500.0 * way * own.drag.clamp(3.0, 10.0);
        own.shove(force, Push::Acceleration);
    }
}

impl Script for Treadmill {
    fn update(&mut self, moment: &mut Moment) {
        for (person, seconds) in std::mem::take(&mut self.people) {
            let bodies: Vec<BodyId> =
                moment.people.iter().filter(|(_, owner)| **owner == person).map(|(body, _)| *body).collect();
            let Some(first) = bodies.first() else { continue };
            let way = Self::way(moment, moment.stage.scene.bodies[*first].pose().position);
            for body in bodies {
                Self::push(moment, body, way);
            }
            if seconds <= CARRIES_ON_FOR_SECONDS {
                self.people.push((person, seconds + moment.seconds));
            }
        }
    }

    fn touched(&mut self, moment: &mut Moment, touch: &Touch) {
        let Some(body) = touch.by else { return };
        let way = Self::way(moment, touch.at);
        if let Some(person) = touch.by_a_person(moment) {
            if !self.people.iter().any(|(known, _)| *known == person) {
                self.people.push((person, 0.0));
            }
        } else {
            let forward = turn_vector(moment.object().place().rotation, FORWARD);
            let further = forward * moment.seconds * way;
            if let Some(node) = moment.added.bodies.iter().position(|own| *own == Some(body)) {
                moment.set_position(node, moment.position(node) + further);
            } else {
                let pose = moment.stage.scene.bodies[body].pose();
                moment.stage.scene.place(body, &Transform { position: pose.position + further, ..pose });
            }
        }
        Self::push(moment, body, way);
    }
}
