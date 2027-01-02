use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::{Local, pose_rotation};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::Stage;

use super::brawl::knock;
use super::rig::{accelerate, change_velocity};
use super::{Fighter, weigh};
use crate::anatomy::{Anatomy, Limb};
use crate::loose::KEPT_LAYERS;
use crate::{Controller, Fighting};

const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FightingState {
    #[default]
    Idle,
    Attacking,
    Blocking,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Report {
    pub aim: [f32; 2],
    pub stick_up: f32,
    pub movement: u8,
    pub stance: FightingState,
    pub weapon: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushKind {
    Force,
    Impulse,
    VelocityChange,
    Acceleration,
}

impl PushKind {
    pub fn to_unity(self) -> u8 {
        match self {
            Self::Force => 0,
            Self::Impulse => 1,
            Self::VelocityChange => 2,
            Self::Acceleration => 5,
        }
    }

    pub fn of_unity(mode: u8) -> Option<Self> {
        Some(match mode {
            0 => Self::Force,
            1 => Self::Impulse,
            2 => Self::VelocityChange,
            5 => Self::Acceleration,
            _ => return None,
        })
    }
}

impl Fighter {
    pub fn is_moved_elsewhere(&self) -> bool {
        !self.controller.has_control
    }

    pub fn hear(&mut self, report: Report) {
        Controller::set_new_look_rotation(&mut self.aim, report.aim);
        self.told = Some(report.stance);
        let weapon = report.weapon.map(usize::from);
        let is_told =
            report.stance == FightingState::Idle || (report.stance == FightingState::Attacking && weapon.is_some());
        if is_told && weapon != self.held.as_ref().map(|held| held.weapon) {
            (self.takes, self.is_disarmed) = (weapon, weapon.is_none());
        }
        self.controller.has_control = false;
        self.controller.set_new_movement_type(report.movement);
        self.standing.set_new_left_stick_y_value(report.stick_up);
    }

    pub(super) fn do_as_told(&mut self, anatomy: &Anatomy, stage: &mut Stage, acts: bool) {
        let Some(stance) = self.told.take() else { return };
        Fighting::set_fight_state(self, anatomy, &mut stage.random, stance);
        let holds_a_gun = self.armament(anatomy).is_some_and(|armament| armament.settings.is_gun);
        if stance == FightingState::Attacking && !holds_a_gun && acts && !self.info.is_dead {
            Fighting::attack(self, anatomy, stage);
        }
    }

    pub fn middle(&self, scene: &Scene) -> Vec3 {
        let sum = self.bodies.iter().fold(Vec3::ZERO, |sum, body| sum + scene.bodies[*body].pose().position);
        sum * (1.0 / self.bodies.len() as f32)
    }

    pub fn rig_average(&self, scene: &Scene) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for body in &self.bodies {
            sum += scene.bodies[*body].pose().position;
        }
        let count = self.bodies.len() as f32;
        vec3(sum.x / count, sum.y / count, sum.z / count)
    }

    pub fn shift(&mut self, scene: &mut Scene, by: Vec3) {
        for body in &self.bodies {
            let pose = scene.bodies[*body].pose();
            scene.place(*body, &Transform { position: pose.position + by, ..pose });
        }
        self.aim.move_by(by);
    }

    /// The game also holds the weapons that are switched off, and the engine clears the speed of a body that is held.
    pub fn hold(&mut self, anatomy: &Anatomy, stage: &mut Stage, on: bool) {
        self.is_held_still = on;
        self.put_away.values_mut().for_each(|held| held.hold_still(on));
        for body in self.put_away.values_mut().flat_map(|held| held.before.iter_mut().flatten()) {
            (body.is_kinematic, body.velocity, body.spin) = (on, Vec3::ZERO, Vec3::ZERO);
        }
        for (body, node) in self.bodies.iter().zip(&anatomy.nodes) {
            if stage.scene.bodies[*body].is_kinematic == on {
                continue;
            }
            if !on {
                let node = &anatomy.tree.nodes[*node];
                let pose = stage.scene.bodies[*body].pose();
                let stored = stage.scene.stored_places.get(body).copied();
                let stored = stored.unwrap_or_else(|| self.holder.local(&pose, UNIT));
                let own = Local { scale: Vec3::from_array(node.scale), ..stored };
                stage.place_colliders(*body, node, &self.holder.holding(own));
            }
            stage.scene.set_kinematic(*body, on);
            if !on {
                weigh(&mut stage.scene, *body);
            }
        }
        if let Some(held) = &mut self.held {
            for node in 0..held.tree.nodes.len() {
                stage.set_kinematic(&mut held.tree, Some(self.holder.pose()), &mut held.added, (node, on));
            }
        }
    }

    /// The order in which the layers change numbers the contacts, and the game goes through a player from the head down.
    pub fn set_collision(&mut self, stage: &mut Stage, is_on: bool) {
        const MEETS_NOBODY: u8 = 18;
        self.layer = if is_on { self.own_layer } else { MEETS_NOBODY };
        let scene = &mut stage.scene;
        for body in self.all_bodies() {
            for shape in scene.shapes_of(body).to_vec() {
                if !KEPT_LAYERS.contains(&scene.shapes[shape].layer) {
                    scene.set_layer(shape, self.layer);
                }
            }
        }
        if let Some(saw) = self.held.as_mut().and_then(|held| held.saw.as_mut()) {
            saw.set_layer(stage, self.layer);
        }
    }

    fn all_bodies(&self) -> impl Iterator<Item = BodyId> {
        self.bodies.iter().chain(self.held.iter().flat_map(|held| &held.bodies)).copied()
    }

    /// The engine takes the rotation of a body whose root moves from the body. Each collider gets its place on the body
    /// anew, with other last bits.
    pub fn move_the_root_by(&mut self, anatomy: &Anatomy, stage: &mut Stage, by: Vec3) {
        let objects: Vec<Local> = self.bodies.iter().map(|body| stage.scene.local_of_the_object(*body)).collect();
        self.holder.move_the_root_by(by);
        for ((body, node), object) in self.bodies.iter().zip(&anatomy.nodes).zip(objects) {
            let node = &anatomy.tree.nodes[*node];
            let held = self.holder.holding(Local { scale: Vec3::from_array(node.scale), ..object });
            let there = held.place();
            let scene = &mut stage.scene;
            let is_held = scene.bodies[*body].is_kinematic;
            let rotation = pose_rotation(scene.bodies[*body].pose().rotation);
            scene.place(*body, &Transform { rotation, ..there });
            if is_held {
                scene.lead(*body, there.position);
            }
            scene.stored_places.insert(*body, object);
            scene.parents.insert(*body, self.holder.clone());
            stage.place_colliders(*body, node, &held);
        }
        self.aim.hang_from(self.holder.clone());
    }

    pub fn carry_by(&mut self, anatomy: &Anatomy, stage: &mut Stage, by: Vec3) {
        for (body, node) in self.bodies.iter().zip(&anatomy.nodes) {
            let node = &anatomy.tree.nodes[*node];
            let pose = stage.scene.bodies[*body].pose();
            let stored = stage.scene.stored_places.get(body).copied();
            let stored = stored.unwrap_or_else(|| self.holder.local(&pose, UNIT));
            let position = self.holder.inverse_point(self.holder.point(stored.position) + by);
            if position == stored.position {
                continue;
            }
            let place = self.holder.point(position);
            stage.scene.place(*body, &Transform { position: place, rotation: pose_rotation(pose.rotation) });
            stage.scene.lead(*body, place);
            stage.scene.stored_places.insert(*body, Local { position, ..stored });
            let own = Local { position, scale: Vec3::from_array(node.scale), ..stored };
            stage.place_colliders(*body, node, &self.holder.holding(own));
        }
        self.carry_the_weapon_by(stage, by);
    }

    fn carry_the_weapon_by(&mut self, stage: &mut Stage, by: Vec3) {
        for node in 0..self.held.as_ref().map_or(0, |held| held.tree.nodes.len()) {
            let Some(held) = self.held.as_ref().filter(|held| held.added.bodies[node].is_some()) else { continue };
            let Some(parent) = held.tree.nodes[node].parent else { continue };
            let (above, own) = (held.object(&self.holder, parent as usize), held.place_of(node));
            let position = above.inverse_point(above.point(own.position) + by);
            self.put_a_part_of_the_weapon(stage, node, Local { position, ..own });
        }
    }

    pub fn push(&self, scene: &mut Scene, limb: Limb, force: Vec3, kind: PushKind) {
        let body = self.bodies[limb as usize];
        match kind {
            PushKind::Force => scene.bodies[body].shove(force, Push::Force),
            PushKind::Impulse => knock(scene, body, force),
            PushKind::VelocityChange => change_velocity(scene, body, force),
            PushKind::Acceleration => accelerate(scene, body, force),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use sf_maps::PhysicsSettings;
    use sf_physics::math::vec3;
    use sf_stage::Stage;

    use crate::Brawl;
    use crate::puppet::{GUN, puppet};

    #[test]
    fn a_weapon_taken_on_the_way_to_the_next_map_meets_nobody_until_the_landing() {
        let (mut stage, mut brawl) = (Stage::new(&PhysicsSettings::default()), Brawl::new(puppet()));
        brawl.join(&mut stage, vec3(0.0, 5.0, 0.0));
        let layers = |stage: &Stage, brawl: &Brawl| {
            let shapes = brawl.fighters[0].all_bodies().flat_map(|body| stage.scene.shapes_of(body).to_vec());
            shapes.map(|shape| stage.scene.shapes[shape].layer).collect::<BTreeSet<_>>()
        };
        brawl.fighters[0].set_collision(&mut stage, false);
        brawl.hand_over(&mut stage, 0, GUN);
        assert_eq!(layers(&stage, &brawl), BTreeSet::from([18]));
        brawl.fighters[0].set_collision(&mut stage, true);
        assert_eq!(layers(&stage, &brawl), BTreeSet::from([8]));
    }
}
