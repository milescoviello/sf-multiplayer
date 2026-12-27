use std::collections::{BTreeMap, BTreeSet};

use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use super::ground::Footing;
use super::rig::{change_velocity, length};
use super::{Event, Fighter, Moment};
use crate::anatomy::{Anatomy, Limb};

const FIRST_LAYER: usize = 8;
const FORCE: f32 = 15.0;
const GUARDED: f32 = 0.5;
const DAMAGE: f32 = 1.5;
const BETWEEN_HITS: f32 = 0.2;
const PARRY_FOR: f32 = 0.3;
const STUNNED_FOR: f32 = 1.5;
const SOONER_AFTER_A_HIT: f32 = 0.1;
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

#[derive(Clone, Debug)]
pub struct Brawl {
    pub anatomy: Anatomy,
    pub fighters: Vec<Fighter>,
    owners: BTreeMap<BodyId, (usize, Limb)>,
    touching: BTreeSet<(usize, usize)>,
}

struct Touch {
    own: (usize, Limb),
    other: Option<BodyId>,
    speed: f32,
    at: Vec3,
}

impl Brawl {
    pub fn new(anatomy: Anatomy) -> Self {
        Self { anatomy, fighters: vec![], owners: BTreeMap::new(), touching: BTreeSet::new() }
    }

    pub fn join(&mut self, stage: &mut Stage, at: Vec3) -> Option<usize> {
        let place = Transform { position: at, rotation: Quat::IDENTITY };
        let found = stage.add(&self.anatomy.tree, Some(place));
        let bodies: Vec<BodyId> = self.anatomy.nodes.iter().map(|node| found[*node]).collect::<Option<_>>()?;
        let free = self.fighters.iter().position(|fighter| fighter.bodies.is_empty());
        let index = free.unwrap_or(self.fighters.len());
        self.owners.extend(bodies.iter().zip(Limb::ALL).map(|(body, limb)| (*body, (index, limb))));
        for shape in stage.scene.shapes.iter_mut().filter(|shape| shape.body.is_some_and(|body| bodies.contains(&body)))
        {
            shape.layer = (FIRST_LAYER + index) as u8;
        }
        let local = |position| Local { position, rotation: Quat::IDENTITY, scale: UNIT };
        let holder = Object::new(local(Vec3::ZERO), [local(at)]);
        let fighter = Fighter::new(&self.anatomy, bodies, holder, &mut stage.scene);
        match self.fighters.get_mut(index) {
            Some(place) => *place = fighter,
            None => self.fighters.push(fighter),
        }
        Some(index)
    }

    pub fn leave(&mut self, stage: &mut Stage, index: usize) {
        for body in std::mem::take(&mut self.fighters[index].bodies) {
            self.owners.remove(&body);
            stage.remove(body);
        }
    }

    pub fn step(&mut self, stage: &mut Stage) {
        self.move_bodies(stage);
        self.swing(stage);
    }

    pub fn move_bodies(&mut self, stage: &mut Stage) {
        let seconds = stage.scene.settings.step_seconds;
        stage.push();
        for fighter in present(&mut self.fighters) {
            fighter.before_the_step(&self.anatomy, &mut stage.scene, seconds);
        }
        let before: Vec<Vec3> = stage.scene.bodies.iter().map(|body| body.velocity).collect();
        stage.scene.step();
        self.collide(&mut stage.scene, &before);
    }

    pub fn swing(&mut self, stage: &mut Stage) {
        let seconds = stage.scene.settings.step_seconds;
        for fighter in present(&mut self.fighters) {
            fighter.swing(&self.anatomy, &mut stage.scene, seconds);
        }
    }

    pub fn every_frame(&mut self, stage: &mut Stage, moment: Moment) {
        for fighter in present(&mut self.fighters) {
            fighter.every_frame(&self.anatomy, &mut stage.scene, moment);
        }
    }

    fn collide(&mut self, scene: &mut Scene, before: &[Vec3]) {
        let mut touching = BTreeSet::new();
        let mut new = Vec::new();
        for ((first, second), contacts) in scene.touches() {
            let mut shapes = [first, second];
            shapes.sort_by_key(|shape| scene.shapes[*shape].body);
            let flips = shapes[0] != first;
            let normal = if flips { -contacts[0].normal } else { contacts[0].normal };
            let (pair, contact) = ((first, second), &contacts[0]);
            touching.insert(pair);
            let bodies = shapes.map(|shape| scene.shapes[shape].body);
            let speed = |body: Option<BodyId>| body.map_or(Vec3::ZERO, |body| before[body]);
            let speed = length(speed(bodies[0]) - speed(bodies[1]));
            for (own, other, normal) in [(0, 1, normal), (1, 0, -normal)] {
                let Some(own) = bodies[own].and_then(|body| self.owners.get(&body).copied()) else { continue };
                let owner_of_other = bodies[other].and_then(|body| self.owners.get(&body));
                if owner_of_other.is_some_and(|(fighter, _)| *fighter == own.0) {
                    continue;
                }
                if !self.touching.contains(&pair) {
                    new.push(Touch { own, other: bodies[other], speed, at: contact.point });
                }
                let shape = shapes[other];
                if owner_of_other.is_none() && Footing::can_stand_on(scene.shapes[shape].layer) {
                    self.fighters[own.0].footing.touch(own.1 as usize, normal, contact.point);
                }
            }
        }
        self.touching = touching;
        for touch in new {
            self.strike(scene, &touch);
        }
    }

    fn strike(&mut self, scene: &mut Scene, touch: &Touch) {
        const LEAST_SPEED: f32 = 5.0;
        let (index, limb) = touch.own;
        let Some(hit) = touch.other else { return };
        let me = &mut self.fighters[index];
        if touch.speed < LEAST_SPEED || !limb.can_hit() || !me.is_hitting() {
            return;
        }
        let target = self.owners.get(&hit).map(|(target, _)| *target);
        if !me.fists.is_first_hit(target, hit) {
            return;
        }
        let toward = me.aim.forward;
        let Some(target) = target else {
            shove(scene, hit, toward * FORCE);
            return;
        };
        let Ok([me, other]) = self.fighters.get_disjoint_mut([index, target]) else { return };
        let is_guarded = other.block.is_up && other.guards_against(toward);
        let force = if is_guarded { FORCE * GUARDED } else { FORCE };
        if !other.block.is_up && other.block.since_start > PARRY_FOR {
            shove(scene, hit, toward * force);
        }
        if me.fists.since_hit[limb as usize] <= BETWEEN_HITS {
            return;
        }
        let (own_torso, other_torso) = (me.body(Limb::Torso), other.body(Limb::Torso));
        if is_guarded && other.block.since_start < PARRY_FOR {
            me.fists.since_attack = -STUNNED_FOR;
            me.events.push(Event::Blocked { target });
            knock(scene, own_torso, -toward * force * 1000.0);
        } else if other.clashes_with(me) {
            me.events.push(Event::Clashed { target, at: touch.at });
            knock(scene, own_torso, toward * -force * 200.0);
        } else {
            me.fists.since_hit[limb as usize] = 0.0;
            me.fists.since_attack = SOONER_AFTER_A_HIT;
            (me.footing.since_grounded, me.gravity, other.gravity) = (0.0, 0.0, 0.0);
            if other.hurt(force * DAMAGE) {
                me.events.push(Event::Hit { target, damage: force * DAMAGE, at: touch.at, toward });
            }
            knock(scene, other_torso, toward * force * other.weakness * 200.0);
            knock(scene, own_torso, toward * force * 100.0);
        }
    }
}

fn present(fighters: &mut [Fighter]) -> impl Iterator<Item = &mut Fighter> {
    fighters.iter_mut().filter(|fighter| !fighter.bodies.is_empty())
}

pub(super) fn knock(scene: &mut Scene, body: BodyId, impulse: Vec3) {
    let share = scene.bodies[body].inverse_mass;
    change_velocity(scene, body, impulse * share);
}

fn shove(scene: &mut Scene, body: BodyId, force: Vec3) {
    const LIGHT: f32 = 300.0;
    const KEPT_BY_LIGHT_THINGS: f32 = 0.3;
    if 1.0 / scene.bodies[body].inverse_mass < LIGHT {
        scene.bodies[body].velocity *= KEPT_BY_LIGHT_THINGS;
    }
    knock(scene, body, force * 100.0);
}
