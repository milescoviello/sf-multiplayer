use sf_physics::math::Vec3;
use sf_physics::script::turn_vector;
use sf_physics::{BodyId, Push};

use super::{FORWARD, Script, Touch};
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone, Default)]
pub struct TreadMill {
    treadmill_people: Vec<TreadmillPerson>,
}

#[derive(Clone)]
struct TreadmillPerson {
    info: usize,
    rigs: Vec<BodyId>,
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
        self.treadmill_people.retain_mut(|TreadmillPerson { info, rigs, time }| {
            let is_still_there = |rig: &&BodyId| moment.people.owner_of(**rig) == Some(*info);
            let there: Vec<BodyId> = rigs.iter().filter(is_still_there).copied().collect();
            let Some(first) = there.first() else { return false };
            let way = Self::way(moment, moment.stage.scene.bodies[*first].pose().position);
            for rig in there {
                Self::push(moment, rig, way);
            }
            let stays = *time <= 0.3;
            *time += moment.seconds;
            stays
        });
    }

    fn on_collision_stay(&mut self, moment: &mut Moment, touch: &Touch) {
        let Some(body) = touch.by else { return };
        let way = Self::way(moment, touch.at);
        if let Some(info) = touch.by_a_person(moment) {
            if !self.treadmill_people.iter().any(|known| known.info == info) {
                let rigs = moment.people.rigs_of(info).to_vec();
                self.treadmill_people.push(TreadmillPerson { info, rigs, time: 0.0 });
            }
        } else {
            let forward = turn_vector(moment.object().place().rotation, FORWARD);
            let further = forward * moment.seconds * way;
            if let Some(node) = moment.added.bodies.iter().position(|own| *own == Some(body)) {
                moment.set_position(node, moment.position(node) + further);
            } else {
                moment.happened.push(Happening::Carry { body, by: further });
            }
        }
        Self::push(moment, body, way);
    }
}
