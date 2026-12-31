use sf_maps::{Call, CallAction, Destructible, Part};
use sf_physics::math::Vec3;
use sf_physics::script::{distance, length};
use sf_physics::{BodyId, Push};

use super::{Script, Touch};
use crate::level::{Happening, middle_in};
use crate::moment::Moment;
use crate::vector;

#[derive(Clone)]
pub struct DestructiblePiece {
    own: Destructible,
    sent_destruction_for_this_piece: bool,
}

impl DestructiblePiece {
    pub fn awake(own: &Destructible) -> Self {
        Self { own: own.clone(), sent_destruction_for_this_piece: false }
    }

    fn breaks(&self, force: Vec3, multiplier: f32, share: f64) -> bool {
        f64::from(length(force)) * f64::from(multiplier) * share > f64::from(self.own.threshold)
    }

    fn collide_online(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if self.sent_destruction_for_this_piece {
            return;
        }
        let mut breaks = (self.own.simple || self.own.event) && self.breaks(force, multiplier, 1.0);
        let mut told = multiplier;
        if !breaks {
            told *= if is_kinematic(moment) { 1.0 } else { 2.0 };
            breaks = self.breaks(force, told, 1.0);
        }
        if breaks {
            self.send_destruct_message(moment, force, told);
            self.sent_destruction_for_this_piece = true;
        }
    }

    fn send_destruct_message(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        moment.happened.push(Happening::Break { node: moment.node, force, multiplier });
        if moment.stage.side.makes_shared_things() {
            self.network_force_destruction(moment, force, multiplier);
        }
    }

    fn shatter(&self, moment: &mut Moment, rig: BodyId, force: Vec3, multiplier: f32) {
        const LOOSE: f64 = 0.8_f32 as f64;
        let share = if is_kinematic(moment) { 1.0 } else { LOOSE };
        if !self.breaks(force, multiplier, share) {
            return;
        }
        if is_kinematic(moment)
            && let Some(node) = self.own.ice_destruction_audio
        {
            moment.asked.push(Call { node, action: CallAction::PlayDestruction });
        }
        let center = moment.object().middle_of_looks(vector(self.own.middle));
        let strength = (f64::from(length(force)) / f64::from(self.own.threshold)) as f32;
        let reach = f64::from(strength) * f64::from(multiplier) * share;
        let parent = moment.own().parent.map_or(moment.node, |parent| parent as usize);
        let children = moment.below(parent);
        for node in children.iter().copied() {
            let Some(body) = moment.stage_body(node).filter(|body| *body != rig) else { continue };
            let other = moment.object_of(node).middle_of_looks(middle_in(&moment.tree.nodes[node]));
            let away = f64::from(distance(center, other));
            if away < reach {
                moment.set_kinematic(node, false);
                let share = (1.0 - away / reach) as f32;
                moment.stage.scene.bodies[body].shove(force * share * 300.0, Push::Impulse);
                moment.happened.push(Happening::Shake(force * multiplier * 0.001));
            }
        }
        moment.set_kinematic(moment.node, false);
        for node in children {
            let is_prop = moment.tree.nodes[node].parts.iter().any(|part| matches!(part, Part::Prop));
            if is_prop && f64::from(distance(center, moment.position(node))) < reach + 2.0 {
                moment.destroy(node);
            }
        }
    }
}

fn is_kinematic(moment: &Moment) -> bool {
    moment.body().is_some_and(|rig| moment.stage.scene.bodies[rig].is_kinematic)
}

impl Script for DestructiblePiece {
    fn on_collision_enter(&mut self, moment: &mut Moment, touch: &Touch) {
        let mass = touch.by.map(|rigidbody| moment.stage.scene.bodies[rigidbody].told_mass());
        let multiplier = match mass {
            Some(mass) if mass > 1000.0 => 50.0,
            Some(mass) if mass > 300.0 => 10.0,
            _ => 1.0,
        };
        let is_without_control =
            touch.by_a_person(moment).is_some_and(|controller| !moment.plays_here.contains(&controller));
        if moment.is_online() && mass.is_some_and(|mass| mass < 300.0) && is_without_control {
            return;
        }
        self.collide(moment, touch.rush * 0.1, multiplier);
    }

    fn collide(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if moment.is_online() {
            self.collide_online(moment, force, multiplier);
        } else {
            self.network_force_destruction(moment, force, multiplier);
        }
    }

    fn network_force_destruction(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if self.own.simple {
            if self.breaks(force, multiplier, 1.0) {
                moment.take_apart();
            }
        } else if self.own.event {
            if self.breaks(force, multiplier, 1.0) {
                moment.asked.extend(self.own.calls.iter().cloned());
            }
        } else if let Some(rig) = moment.body() {
            self.shatter(moment, rig, force, multiplier);
        }
    }
}
