use serde::{Deserialize, Serialize};
use sf_maps::{Collider, Part, Shape};
use sf_physics::math::{Quat, Vec3};
use sf_physics::script::{distance, turn_vector};
use sf_physics::unity::{self, Local, Object, Outline};
use sf_physics::{BodyId, Cast, Form, Push, Scene, ShapeId};
use sf_stage::{Level, Stage};

use crate::body_part::BodyPart;
use crate::fighter::{Brawl, Piece};
use crate::loose::KEPT_LAYERS;
use crate::trigger_damage_once::TriggerDamageOnce;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const FARTHEST: f32 = 50.0;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Effect {
    Burns { damage_per_second: f32, push_per_second: f32 },
    Blows { force: f32, range: f32 },
    DamagesOnce,
    TellsTheMap,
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
    pub before: Local,
    pub is_on: bool,
}

#[derive(Clone, Copy)]
enum Carrier {
    Fighter(usize),
    Level { id: u64, node: usize },
    Device { id: u64, node: usize },
}

pub(crate) struct Volume {
    carrier: Carrier,
    effect: Effect,
    pub zone: sf_physics::Zone,
}

pub(crate) struct Reached {
    carrier: Carrier,
    shape: ShapeId,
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
    fn sees_as_far_as(scene: &mut Scene, from: Vec3, along: Vec3, layers: u32) -> f32 {
        let is_met = |layer: u8| layers >> (layer % 32) & 1 == 1;
        let shapes = scene.nearest(&Cast { from, along, reach: FARTHEST, radius: 0.0 }, |shape| is_met(shape.layer));
        shapes.map_or(FARTHEST, |(_, hit)| hit.distance.min(FARTHEST))
    }

    pub(crate) fn aim_the_zones(&mut self, stage: &mut Stage) {
        for index in 0..self.fighters.len() {
            let Some(held) = &self.fighters[index].held else { continue };
            let armament = &self.anatomy.armory[held.weapon];
            let Some((zone, node)) = armament.zone.zip(armament.node_of_the_zone()) else { continue };
            let mut reach = held.reach.unwrap_or(Reach { now: zone.at, before: zone.at, is_on: false });
            reach.before = reach.now;
            reach.is_on = held.tree.nodes[node].active;
            if let Some(layers) = zone.stops_at_layers.filter(|_| reach.is_on)
                && let Some(own) = self.fighters[index].aim_the_sight(&self.anatomy, stage)
            {
                let along = turn_vector(own.rotation, FORWARD);
                let length = Self::sees_as_far_as(&mut stage.scene, own.position, along, layers);
                let now = self.fighters[index].stretch_the_sight(&self.anatomy, stage, length);
                reach.now = now.unwrap_or(reach.now);
            }
            if let Some(held) = &mut self.fighters[index].held {
                held.reach = Some(reach);
            }
        }
    }

    fn volumes_of(level: &Level, carried_by: impl Fn(usize) -> Carrier) -> impl Iterator<Item = Volume> {
        level.active_triggers().filter_map(move |node| {
            let parts = &level.tree.nodes[node].parts;
            let effect = parts.iter().find_map(|part| match *part {
                Part::BurnsInside { damage_per_second, push_per_second } => {
                    Some(Effect::Burns { damage_per_second, push_per_second })
                }
                Part::TriggerDamageOnce { .. } => Some(Effect::DamagesOnce),
                Part::ParticleTrigger { .. } | Part::WobbleTrigger { .. } => Some(Effect::TellsTheMap),
                _ => None,
            })?;
            let (center, size) = parts.iter().find_map(|part| match part {
                Part::Collider(Collider {
                    trigger: true, enabled: true, shape: Shape::Box { center, size }, ..
                }) => Some((Vec3::from_array(*center), Vec3::from_array(*size))),
                _ => None,
            })?;
            let (object, outline) = (level.object_of(node), Outline::Box { size });
            let carrier = level.body_with(node);
            let place = match carrier {
                Some((above, _)) => unity::place_in_body(&level.object_of(above), &object, center, outline),
                None => unity::place_in_world(&object, center, outline),
            };
            let body = carrier.map(|(_, body)| body);
            let layer = level.tree.nodes[node].layer;
            let zone = sf_physics::Zone { body, place, half: half(&object, outline), layer };
            Some(Volume { carrier: carried_by(node), effect, zone })
        })
    }

    pub(crate) fn volumes(&self) -> Vec<Volume> {
        let mut found = Vec::new();
        for (index, fighter) in self.fighters.iter().enumerate() {
            let Some(held) = &fighter.held else { continue };
            let armament = &self.anatomy.armory[held.weapon];
            let trigger = armament.zone.and_then(|zone| zone.trigger);
            let Some(trigger) = trigger.filter(|_| held.reach.is_some_and(|reach| reach.is_on)) else { continue };
            let Some([weapon, object]) = fighter.weapon_and_zone(&self.anatomy, &trigger) else { continue };
            let outline = Outline::Box { size: trigger.size };
            let place = unity::place_in_body(&weapon, &object, trigger.center, outline);
            let is_a_trigger = |part: &Part| matches!(part, Part::Collider(own) if own.trigger);
            let own_layer = armament.tree.nodes.iter().find(|node| node.parts.iter().any(is_a_trigger));
            let kept = own_layer.map(|node| node.layer).filter(|layer| KEPT_LAYERS.contains(layer));
            let (body, half, layer) = (Some(held.body()), half(&object, outline), kept.unwrap_or(fighter.layer));
            let zone = sf_physics::Zone { body, place, half, layer };
            found.push(Volume { carrier: Carrier::Fighter(index), effect: trigger.effect, zone });
        }
        for (id, level) in &self.levels {
            found.extend(Self::volumes_of(level, |node| Carrier::Level { id: *id, node }));
        }
        for (id, device) in &self.devices {
            found.extend(Self::volumes_of(&device.level, |node| Carrier::Device { id: *id, node }));
        }
        found
    }

    pub(crate) fn what_the_volumes_reach(&self, scene: &Scene, volumes: &[(Volume, Vec<ShapeId>)]) -> Vec<Reached> {
        let mut found = Vec::new();
        for (Volume { carrier, effect, zone }, inside) in volumes {
            let Some(rotation) = self.rotation_of(*carrier) else { continue };
            let toward = turn_vector(rotation, FORWARD);
            for shape in inside.iter().filter(|shape| scene.still_meets(zone, **shape)) {
                let Some(body) = scene.shapes[*shape].body else { continue };
                found.push(Reached { carrier: *carrier, shape: *shape, body, effect: *effect, toward });
            }
        }
        found
    }

    fn rotation_of(&self, carrier: Carrier) -> Option<Quat> {
        let place = match carrier {
            Carrier::Fighter(index) => {
                let fighter = &self.fighters[index];
                let trigger = self.anatomy.armory[fighter.held.as_ref()?.weapon].zone?.trigger?;
                fighter.weapon_and_zone(&self.anatomy, &trigger)?[1].place()
            }
            Carrier::Level { id, node } => self.levels.get(&id)?.place_of(node),
            Carrier::Device { id, node } => self.devices.get(&id)?.level.place_of(node),
        };
        Some(place.rotation)
    }

    fn is_on_the_object_of_its_body(&self, shape: ShapeId, body: BodyId) -> bool {
        let added = match self.owners.get(&body) {
            Some((_, Piece::Limb(_))) => return true,
            Some((fighter, Piece::Weapon)) => self.fighters[*fighter].held.as_ref().map(|held| &held.added),
            None => {
                let of_a_device = self.device_bodies.get(&body).and_then(|device| self.devices.get(device));
                let on_a_map = || self.levels.values().find(|level| level.node_of(body).is_some());
                let loose = self.loose.get(&body).map(|loose| &loose.added);
                let lies = || loose.or_else(|| Some(&self.empties.get(&body)?.added));
                lies().or_else(|| Some(&of_a_device.map(|device| &device.level).or_else(on_a_map)?.added))
            }
        };
        added.is_some_and(|added| added.is_on_the_object_of_a_body(shape))
    }

    pub(crate) fn feel(&mut self, stage: &mut Stage, Reached { carrier, shape, body, effect, toward }: Reached) {
        let struck = self.owners.get(&body).copied();
        let by = if let Carrier::Fighter(index) = carrier { Some(index) } else { None };
        match effect {
            Effect::Burns { damage_per_second, push_per_second } => {
                let decides = by.or(struck.map(|(target, _)| target));
                let is_own = by.is_some() && struck.map(|(target, _)| target) == by;
                if is_own || decides.is_some_and(|fighter| self.fighters[fighter].is_moved_elsewhere()) {
                    return;
                }
                if self.body_part(body).is_none() {
                    return;
                }
                let seconds = stage.scene.settings.step_seconds;
                BodyPart::take_damage(self, stage, body, damage_per_second * seconds, None);
                self.shakes.push(toward * seconds);
                stage.scene.bodies[body].shove(toward * seconds * push_per_second, Push::Acceleration);
                stage.scene.slow_down(body, 0.0);
            }
            Effect::DamagesOnce => {
                if let Carrier::Device { id, node } = carrier {
                    TriggerDamageOnce::on_trigger_stay(self, stage, (id, node), body, toward);
                }
            }
            Effect::TellsTheMap => {
                if let Carrier::Level { id, node } = carrier
                    && self.is_on_the_object_of_its_body(shape, body)
                    && let Some(level) = self.levels.get_mut(&id)
                {
                    level.on_trigger_stay(stage, node, body);
                }
            }
            Effect::Blows { force, range } => {
                let held = by.and_then(|by| self.fighters[by].held.as_ref());
                let Some(weapon) = held.map(crate::Held::body) else { return };
                let place = |body: BodyId| stage.scene.bodies[body].pose().position;
                let (range, away) = (f64::from(range), f64::from(distance(place(weapon), place(body))));
                let share = (((range - away) / range) as f32).clamp(0.0, 1.0);
                stage.scene.bodies[body].shove(toward * force * share, Push::Force);
                if let Some((target, _)) = struck {
                    self.fighters[target].standing.gravity = 0.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Collider, Node, Part, Shape, Surface, Tree};
    use sf_physics::math::vec3;

    use sf_stage::{Frame, Happening};

    use super::{Carrier, Effect, Reached};
    use crate::News;
    use crate::puppet::two_players;

    #[test]
    fn a_flame_burns_without_naming_who_holds_it() {
        let (mut stage, mut brawl) = two_players(false);
        let effect = Effect::Burns { damage_per_second: 100.0, push_per_second: 0.0 };
        let body = brawl.fighters[1].bodies[8];
        brawl.feel(
            &mut stage,
            Reached { carrier: Carrier::Fighter(0), shape: 0, body, effect, toward: vec3(0.0, 0.0, 1.0) },
        );
        let own = &brawl.fighters[1];
        assert!(own.health_handler.health < 100.0 && own.controller.damager.is_none());
    }

    fn trigger_at(along: f32, does: Part) -> Node {
        let shape = Shape::Box { center: [0.0; 3], size: [4.0, 40.0, 4.0] };
        let surface = Surface::default();
        let collider = Collider { file_order: 0, shape, trigger: true, enabled: true, surface, hazard: None };
        Node {
            name: "Trigger".into(),
            parent: None,
            active: true,
            layer: 0,
            position: [0.0, 0.0, along],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: vec![Part::Collider(collider), does],
            file_orders: vec![],
        }
    }

    #[test]
    fn a_laser_of_the_map_burns_who_stands_in_it_and_spares_who_travels() {
        let (mut stage, mut brawl) = two_players(false);
        let laser = trigger_at(-5.0, Part::BurnsInside { damage_per_second: 100.0, push_per_second: 0.0 });
        brawl.enter(&mut stage, &Tree { name: "Map".into(), nodes: vec![laser] });
        let health =
            |brawl: &crate::Brawl| brawl.fighters.iter().map(|own| own.health_handler.health).collect::<Vec<_>>();
        stage.scene.layers_met.iter_mut().for_each(|met| *met &= !(1 << 18));
        brawl.fighters[1].set_collision(&mut stage, false);
        brawl.step(&mut stage);
        assert_eq!(health(&brawl), [100.0, 100.0]);
        brawl.fighters[1].set_collision(&mut stage, true);
        brawl.step(&mut stage);
        let [outside, inside] = [0, 1].map(|index| health(&brawl)[index]);
        assert!(outside > 99.0 && inside < 99.0, "{outside} and {inside}");
    }

    #[test]
    fn who_rushes_through_dust_is_heard_once_in_half_a_second_and_draws_three_numbers() {
        let (mut stage, mut brawl) = two_players(false);
        let dust = trigger_at(-5.0, Part::ParticleTrigger { particles: None, multiplier: 0.05, cap: 3, clips: 1 });
        brawl.enter(&mut stage, &Tree { name: "Map".into(), nodes: vec![dust] });
        brawl.levels.values_mut().for_each(|level| level.update(&mut stage, Frame::of(0.6)));
        let mut draws_at = |speed: f32| {
            for body in brawl.fighters[1].bodies.clone() {
                stage.scene.bodies[body].velocity = vec3(0.0, speed, 0.0);
            }
            let mut before = stage.random.clone();
            brawl.step(&mut stage);
            (0..100).find(|_| before.state() == stage.random.state() || before.next_state() == 0).expect("few draws")
        };
        assert_eq!([draws_at(9.0), draws_at(12.0), draws_at(12.0)], [0, 3, 0]);
        let heard = brawl.news.iter().filter(|news| {
            matches!(news, News::Happened { what: Happening::PlayedOneShot { clip: 0, pitch: Some(_), .. }, .. })
        });
        assert_eq!(heard.count(), 1);
    }

    #[test]
    fn a_bush_leans_the_way_somebody_runs_through_it() {
        let (mut stage, mut brawl) = two_players(false);
        let mut trigger = trigger_at(-5.0, Part::WobbleTrigger { multiplier: 0.001 });
        trigger.parts.push(Part::Wobble {
            friction: 0.9,
            movement_multiplier: 2.0,
            input_velocity: 0.0,
            lerp_back_speed: 0.1,
        });
        let sways = Part::WobbleRotation { wobble: 0, rotation_amount: 10.0, save_start_value: false, speed: 0.0 };
        let pivot = Node { parts: vec![sways], ..trigger.clone() };
        brawl.enter(&mut stage, &Tree { name: "Map".into(), nodes: vec![trigger, pivot] });
        for _ in 0..3 {
            for body in brawl.fighters[1].bodies.clone() {
                stage.scene.bodies[body].velocity = vec3(0.0, 0.0, 9.0);
            }
            brawl.step(&mut stage);
            brawl.levels.values_mut().for_each(|level| level.update(&mut stage, Frame::of(0.02)));
        }
        let turned = brawl.levels.values().map(|level| level.object_of(1).place().rotation.x).next();
        assert!(turned.is_some_and(|turned| turned > 0.0), "{turned:?}");
    }
}
