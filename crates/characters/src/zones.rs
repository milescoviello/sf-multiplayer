use serde::{Deserialize, Serialize};
use sf_maps::Part;
use sf_physics::casts::ray;
use sf_physics::math::Vec3;
use sf_physics::script::{distance, turn_vector};
use sf_physics::unity::{self, Local, Object, Outline};
use sf_physics::{BodyId, Form, Push, Scene, ShapeId};
use sf_stage::Stage;

use crate::fighter::{Brawl, Means, Piece};

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const FARTHEST: f32 = 50.0;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Effect {
    Burns { damage_per_second: f32, push_per_second: f32 },
    Blows { force: f32, range: f32 },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Trigger {
    pub effect: Effect,
    pub within: Option<Local>,
    pub center: Vec3,
    pub size: Vec3,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub part: usize,
    pub at: Local,
    pub is_always_on: bool,
    pub stops_at_layers: Option<u32>,
    pub trigger: Option<Trigger>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub now: Local,
    pub is_on: bool,
}

pub(crate) struct Volume {
    by: Option<usize>,
    effect: Effect,
    pub zone: sf_physics::Zone,
}

pub(crate) struct Reached {
    by: Option<usize>,
    body: BodyId,
    effect: Effect,
    toward: Vec3,
}

fn half(object: &Object, outline: Outline) -> Vec3 {
    match unity::form(object, outline) {
        Form::Box { half } => half,
        _ => Vec3::ZERO,
    }
}

impl Brawl {
    fn sees_as_far_as(&self, scene: &Scene, from: Vec3, along: Vec3, layers: u32) -> f32 {
        let is_met = |layer: u8| layers >> (layer % 32) & 1 == 1;
        let shapes = scene
            .nearest(|shape, place| is_met(shape.layer).then(|| ray(&shape.form, place, from, along, FARTHEST))?);
        let facets = self.facets.iter().filter(|facet| is_met(facet.layer));
        let facets = facets.filter_map(|facet| facet.meets(from, along, FARTHEST));
        shapes.map(|(_, hit)| hit).into_iter().chain(facets).map(|hit| hit.distance).fold(FARTHEST, f32::min)
    }

    pub(crate) fn aim_the_zones(&mut self, stage: &mut Stage) {
        for index in 0..self.fighters.len() {
            let Some(held) = &self.fighters[index].held else { continue };
            let Some(zone) = self.anatomy.armory[held.weapon].zone else { continue };
            let mut reach = held.reach.unwrap_or(Reach { now: zone.at, is_on: false });
            reach.is_on = held.is_active || zone.is_always_on;
            if let Some(layers) = zone.stops_at_layers.filter(|_| reach.is_on)
                && let Some(own) = self.fighters[index].aim_the_sight(&self.anatomy, stage)
            {
                let along = turn_vector(own.rotation, FORWARD);
                let length = self.sees_as_far_as(&stage.scene, own.position, along, layers);
                let now = self.fighters[index].stretch_the_sight(&self.anatomy, stage, length);
                reach.now = now.unwrap_or(reach.now);
            }
            if let Some(held) = &mut self.fighters[index].held {
                held.reach = Some(reach);
            }
        }
        self.aim_the_planted_beams(&stage.scene);
    }

    fn aim_the_planted_beams(&mut self, scene: &Scene) {
        let mut seen = Vec::new();
        for device in self.devices.values().filter(|device| !device.sights.is_empty()) {
            let Some(tree) = self.device_tree(device.source) else { continue };
            for (index, (node, _)) in device.sights.iter().enumerate() {
                let layers = tree.nodes[*node].parts.iter().find_map(|part| match part {
                    Part::ReachesAsFarAsItSees { layers } => Some(*layers),
                    _ => None,
                });
                let own = device.place(tree, *node, scene);
                let along = turn_vector(own.rotation, FORWARD);
                let length = self.sees_as_far_as(scene, own.position, along, layers.unwrap_or(u32::MAX));
                seen.push((device.id, index, length));
            }
        }
        for (id, index, length) in seen {
            if let Some(device) = self.devices.get_mut(&id) {
                device.sights[index].1 = length;
            }
        }
    }

    fn planted_beams(&self, scene: &Scene) -> Vec<Volume> {
        let mut found = Vec::new();
        for device in self.devices.values().filter(|device| !device.sights.is_empty()) {
            let Some(tree) = self.device_tree(device.source) else { continue };
            for (node, own) in tree.nodes.iter().enumerate().filter(|(_, own)| own.active) {
                let burns = own.parts.iter().find_map(|part| match *part {
                    Part::BurnsInside { damage_per_second, push_per_second } => {
                        Some(Effect::Burns { damage_per_second, push_per_second })
                    }
                    _ => None,
                });
                let shape = own.parts.iter().find_map(|part| match part {
                    Part::Collider(collider) if collider.trigger => Some(&collider.shape),
                    _ => None,
                });
                let (Some(effect), Some(sf_maps::Shape::Box { center, size })) = (burns, shape) else { continue };
                let (center, size) = (Vec3::from_array(*center), Vec3::from_array(*size));
                let object = device.object(tree, node, scene);
                let outline = Outline::Box { size };
                let place = unity::place_in_world(&object, center, outline);
                let zone = sf_physics::Zone { body: None, place, half: half(&object, outline) };
                found.push(Volume { by: None, effect, zone });
            }
        }
        found
    }

    pub(crate) fn volumes(&self, scene: &Scene) -> Vec<Volume> {
        let mut found = Vec::new();
        for (index, fighter) in self.fighters.iter().enumerate() {
            let Some(held) = &fighter.held else { continue };
            let trigger = self.anatomy.armory[held.weapon].zone.and_then(|zone| zone.trigger);
            let Some(trigger) = trigger.filter(|_| held.reach.is_some_and(|reach| reach.is_on)) else { continue };
            let Some([weapon, object]) = fighter.weapon_and_zone(&self.anatomy, &trigger) else { continue };
            let outline = Outline::Box { size: trigger.size };
            let place = unity::place_in_body(&weapon, &object, trigger.center, outline);
            let zone = sf_physics::Zone { body: Some(held.body()), place, half: half(&object, outline) };
            found.push(Volume { by: Some(index), effect: trigger.effect, zone });
        }
        found.extend(self.planted_beams(scene));
        found
    }

    pub(crate) fn what_the_volumes_reach(&self, scene: &Scene, volumes: &[(Volume, Vec<ShapeId>)]) -> Vec<Reached> {
        let mut found = Vec::new();
        for (Volume { by, effect, zone }, inside) in volumes {
            let rotation = by.map_or(Some(zone.place.rotation), |index| {
                let fighter = &self.fighters[index];
                let trigger = self.anatomy.armory[fighter.held.as_ref()?.weapon].zone?.trigger?;
                Some(fighter.weapon_and_zone(&self.anatomy, &trigger)?[1].place().rotation)
            });
            let Some(toward) = rotation.map(|rotation| turn_vector(rotation, FORWARD)) else { continue };
            for shape in inside.iter().filter(|shape| scene.still_meets(zone, **shape)) {
                let Some(body) = scene.shapes[*shape].body else { continue };
                found.push(Reached { by: *by, body, effect: *effect, toward });
            }
        }
        found
    }

    pub(crate) fn feel(&mut self, scene: &mut Scene, Reached { by, body, effect, toward }: Reached) {
        let struck = self.owners.get(&body).copied();
        match effect {
            Effect::Burns { damage_per_second, push_per_second } => {
                let decides = by.or(struck.map(|(target, _)| target));
                let is_own = by.is_some() && struck.map(|(target, _)| target) == by;
                if is_own || decides.is_some_and(|fighter| self.fighters[fighter].is_moved_elsewhere()) {
                    return;
                }
                let seconds = scene.settings.step_seconds;
                let damage = damage_per_second * seconds;
                match struck {
                    Some((target, Piece::Limb(limb))) => {
                        let damage = damage * self.anatomy.softness[limb as usize];
                        match by {
                            Some(by) => self.wound(by, target, damage, Means::Throw, None),
                            None => self.hurt_by_nobody(target, damage),
                        }
                    }
                    None if self.snake_with(body).is_some() => self.hurt_the_snake(body, |softness| damage * softness),
                    _ => return,
                }
                self.shakes.push(toward * seconds);
                let body = &mut scene.bodies[body];
                body.shove(toward * seconds * push_per_second, Push::Acceleration);
                body.velocity *= 0.0;
            }
            Effect::Blows { force, range } => {
                let held = by.and_then(|by| self.fighters[by].held.as_ref());
                let Some(weapon) = held.map(crate::Held::body) else { return };
                let place = |body: BodyId| scene.bodies[body].pose().position;
                let (range, away) = (f64::from(range), f64::from(distance(place(weapon), place(body))));
                let share = (((range - away) / range) as f32).clamp(0.0, 1.0);
                scene.bodies[body].shove(toward * force * share, Push::Force);
                if let Some((target, _)) = struck {
                    self.fighters[target].gravity = 0.0;
                }
            }
        }
    }
}
