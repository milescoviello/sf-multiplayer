use sf_maps::{Destructible, Part};
use sf_physics::Push;
use sf_physics::math::Vec3;
use sf_physics::script::{distance, length};

use super::{Script, Touch};
use crate::level::{Happening, Moment};
use crate::vector;

pub struct Piece {
    pub makeup: Destructible,
    pub is_reported: bool,
}

impl Piece {
    fn is_held(moment: &Moment) -> bool {
        moment.body().is_some_and(|body| moment.stage.scene.bodies[body].is_kinematic)
    }

    fn is_too_much(&self, force: Vec3, multiplier: f64) -> bool {
        f64::from(length(force)) * multiplier > f64::from(self.makeup.threshold)
    }

    /// Online the game asks twice as hard for loose pieces, once for each piece, and tells the others.
    fn report(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if self.is_reported {
            return;
        }
        let yields_at_once =
            (self.makeup.simple || self.makeup.event) && self.is_too_much(force, f64::from(multiplier));
        let multiplier = if yields_at_once || Self::is_held(moment) { multiplier } else { multiplier * 2.0 };
        if yields_at_once || self.is_too_much(force, f64::from(multiplier)) {
            self.is_reported = true;
            moment.happened.push(Happening::Break { node: moment.node, force, multiplier });
            self.broken(moment, force, multiplier);
        }
    }

    fn shatter(&self, moment: &mut Moment, force: Vec3, multiplier: f64) {
        const SHOVE: f32 = 300.0;
        const PROPS_REACH_FURTHER: f64 = 2.0;
        let center = moment.object().middle_of_looks(vector(self.makeup.middle));
        let reach = f64::from((f64::from(length(force)) / f64::from(self.makeup.threshold)) as f32) * multiplier;
        let around = moment.own().parent.map_or(moment.node, |parent| parent as usize);
        let near = moment.below(around);
        let own = moment.node;
        for node in near.iter().copied().filter(|node| *node != own) {
            let Some(body) = moment.stage_body(node) else { continue };
            let away = f64::from(distance(center, moment.object_of(node).middle_of_looks(middle_of(moment, node))));
            if away < reach {
                moment.set_kinematic(node, false);
                let share = (1.0 - away / reach) as f32;
                moment.stage.scene.bodies[body].shove(force * share * SHOVE, Push::Impulse);
            }
        }
        moment.set_kinematic(own, false);
        for node in near {
            let is_prop = moment.tree.nodes[node].parts.iter().any(|part| matches!(part, Part::Prop));
            let away = f64::from(distance(center, moment.position(node)));
            if is_prop && away < reach + PROPS_REACH_FURTHER {
                moment.destroy(node);
            }
        }
    }
}

fn middle_of(moment: &Moment, node: usize) -> Vec3 {
    let middle = moment.tree.nodes[node].parts.iter().find_map(|part| match part {
        Part::Destructible(piece) => Some(vector(piece.middle)),
        _ => None,
    });
    middle.unwrap_or(Vec3::ZERO)
}

impl Script for Piece {
    fn touched(&mut self, moment: &mut Moment, touch: &Touch) {
        const HEAVY: f32 = 300.0;
        const VERY_HEAVY: f32 = 1000.0;
        if !touch.is_new || moment.is_online && touch.by_a_person(moment).is_some() {
            return;
        }
        let mass = touch.by.map_or(0.0, |body| moment.stage.scene.bodies[body].mass);
        let multiplier = match mass {
            mass if mass > VERY_HEAVY => 50.0,
            mass if mass > HEAVY => 10.0,
            _ => 1.0,
        };
        self.struck(moment, touch.rush * 0.1, multiplier);
    }

    fn struck(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if moment.is_online {
            self.report(moment, force, multiplier);
        } else {
            self.broken(moment, force, multiplier);
        }
    }

    fn broken(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        const LOOSE_PIECES_TAKE: f64 = 0.8_f32 as f64;
        let multiplier = f64::from(multiplier);
        if self.makeup.simple || self.makeup.event {
            if self.is_too_much(force, multiplier) && self.makeup.simple {
                moment.take_apart();
            } else if self.is_too_much(force, multiplier) {
                moment.asked.extend(self.makeup.calls.iter().cloned());
            }
            return;
        }
        let multiplier = if Self::is_held(moment) { multiplier } else { multiplier * LOOSE_PIECES_TAKE };
        if self.is_too_much(force, multiplier) {
            self.shatter(moment, force, multiplier);
        }
    }
}
