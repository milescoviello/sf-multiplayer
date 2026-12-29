use sf_physics::math::{Transform, Vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::pose_rotation;
use sf_physics::{BodyId, Push};

use super::{FORWARD, Script, Touch};
use crate::level::Moment;

#[derive(Clone, Default)]
pub struct TreadMill {
    treadmill_people: Vec<TreadmillPerson>,
}

#[derive(Clone)]
struct TreadmillPerson {
    info: usize,
    time: f32,
}

impl TreadMill {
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

impl Script for TreadMill {
    fn update(&mut self, moment: &mut Moment) {
        for TreadmillPerson { info, time } in std::mem::take(&mut self.treadmill_people) {
            let rigs: Vec<BodyId> =
                moment.people.iter().filter(|(_, owner)| **owner == info).map(|(body, _)| *body).collect();
            let Some(first) = rigs.first() else { continue };
            let way = Self::way(moment, moment.stage.scene.bodies[*first].pose().position);
            for rig in rigs {
                Self::push(moment, rig, way);
            }
            if time <= 0.3 {
                self.treadmill_people.push(TreadmillPerson { info, time: time + moment.seconds });
            }
        }
    }

    fn on_collision_stay(&mut self, moment: &mut Moment, touch: &Touch) {
        let Some(body) = touch.by else { return };
        let way = Self::way(moment, touch.at);
        if let Some(info) = touch.by_a_person(moment) {
            if !self.treadmill_people.iter().any(|known| known.info == info) {
                self.treadmill_people.push(TreadmillPerson { info, time: 0.0 });
            }
        } else {
            let forward = turn_vector(moment.object().place().rotation, FORWARD);
            let further = forward * moment.seconds * way;
            if let Some(node) = moment.added.bodies.iter().position(|own| *own == Some(body)) {
                moment.set_position(node, moment.position(node) + further);
            } else {
                let pose = moment.stage.scene.bodies[body].pose();
                let rotation = pose_rotation(pose.rotation);
                moment.stage.scene.place(body, &Transform { position: pose.position + further, rotation });
            }
        }
        Self::push(moment, body, way);
    }
}
