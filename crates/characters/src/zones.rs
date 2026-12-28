use sf_maps::Part;
use sf_physics::casts::ray;
use sf_physics::math::{Mat33, Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Local, Object, look_along};
use sf_physics::{BodyId, Form, Push, Scene, Shape};

use crate::fighter::{Brawl, Means, Piece};

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };
const FARTHEST: f32 = 50.0;

#[derive(Clone, Copy, Debug)]
pub enum Effect {
    Burns { damage_per_second: f32, push_per_second: f32 },
    Blows { force: f32, range: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    pub effect: Effect,
    pub within: Option<Local>,
    pub center: Vec3,
    pub half: Vec3,
}

#[derive(Clone, Copy, Debug)]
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

pub(crate) struct Reached {
    by: Option<usize>,
    body: BodyId,
    effect: Effect,
    toward: Vec3,
}

fn world(scene: &Scene, weapon: BodyId, chain: &[Local]) -> Object {
    let Transform { position, rotation } = scene.bodies[weapon].pose();
    let weapon = Local { position, rotation, scale: UNIT };
    match chain {
        [] => Object::new(weapon, []),
        [first, rest @ ..] => Object::new(*first, rest.iter().copied().chain([weapon])),
    }
}

struct Boxed {
    place: Transform,
    half: Vec3,
}

impl Boxed {
    fn of(object: &Object, center: Vec3, half: Vec3) -> Self {
        let middle = object.point(center);
        let reach = |side: Vec3| (object.point(center + side) - middle).magnitude();
        let half = vec3(reach(vec3(half.x, 0.0, 0.0)), reach(vec3(0.0, half.y, 0.0)), reach(vec3(0.0, 0.0, half.z)));
        Self { place: Transform { position: middle, rotation: object.place().rotation }, half }
    }

    fn all_inside(&self, scene: &Scene, by: Option<usize>, effect: Effect) -> Vec<Reached> {
        let toward = turn_vector(self.place.rotation, FORWARD);
        let met = scene.shapes.iter().filter(|shape| self.overlaps(&shape.form, &place_of(scene, shape)));
        met.filter_map(|shape| Some(Reached { by, body: shape.body?, effect, toward })).collect()
    }

    fn distance(&self, point: Vec3) -> f32 {
        let local = self.place.rotation.rotate_inverse(point - self.place.position);
        let [x, y, z] = local.to_array();
        let half = self.half;
        (local - vec3(x.clamp(-half.x, half.x), y.clamp(-half.y, half.y), z.clamp(-half.z, half.z))).magnitude()
    }

    fn overlaps_box(&self, place: &Transform, half: Vec3) -> bool {
        let (own, other) = (Mat33::from_quat(self.place.rotation).columns, Mat33::from_quat(place.rotation).columns);
        let away = place.position - self.place.position;
        let crossed = own.iter().flat_map(|one| other.iter().map(|two| one.cross(*two)));
        let axes = own.into_iter().chain(other).chain(crossed);
        axes.filter(|axis| axis.magnitude_squared() > 1e-8).all(|axis| {
            let reach = |[x, y, z]: [Vec3; 3], half: Vec3| {
                (x.dot(axis) * half.x).abs() + (y.dot(axis) * half.y).abs() + (z.dot(axis) * half.z).abs()
            };
            away.dot(axis).abs() <= reach(own, self.half) + reach(other, half)
        })
    }

    fn overlaps(&self, form: &Form, place: &Transform) -> bool {
        const ROUNDS: usize = 40;
        match form {
            Form::Box { half } => self.overlaps_box(place, *half),
            Form::Sphere { radius } => self.distance(place.position) <= *radius,
            Form::Hull(solid) => solid.meets_box(place, self.half, &self.place),
            Form::Capsule(capsule) => {
                let along = place.rotation.rotate(vec3(capsule.half_height, 0.0, 0.0));
                let at = |share: f32| self.distance(place.position + along * share);
                let (mut low, mut high) = (-1.0_f32, 1.0_f32);
                for _ in 0..ROUNDS {
                    let third = (high - low) / 3.0;
                    if at(low + third) < at(high - third) { high -= third } else { low += third }
                }
                at(f32::midpoint(low, high)) <= capsule.radius
            }
        }
    }
}

fn place_of(scene: &Scene, shape: &Shape) -> Transform {
    shape.body.map_or(shape.place, |body| scene.bodies[body].pose().child(&shape.place))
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

    pub(crate) fn aim_the_zones(&mut self, scene: &Scene) {
        for index in 0..self.fighters.len() {
            let Some(held) = &self.fighters[index].held else { continue };
            let Some(zone) = self.anatomy.armory[held.weapon].zone else { continue };
            let (weapon, mut reach) = (held.body(), held.reach.unwrap_or(Reach { now: zone.at, is_on: false }));
            reach.is_on = held.is_active || zone.is_always_on;
            if let Some(layers) = zone.stops_at_layers.filter(|_| reach.is_on) {
                let own = world(scene, weapon, &[reach.now]).place();
                let length = self.sees_as_far_as(scene, own.position, turn_vector(own.rotation, FORWARD), layers);
                let base = world(scene, weapon, &[]);
                let forward = turn_vector(scene.bodies[weapon].pose().rotation, FORWARD);
                let turn = look_along(vec3(0.0, forward.y, forward.z));
                let at = base.point(zone.at.position);
                reach.now = Local {
                    position: base.inverse_point(vec3(0.0, at.y, at.z)),
                    rotation: scene.bodies[weapon].pose().rotation.conjugate() * turn,
                    scale: vec3(zone.at.scale.x, zone.at.scale.y, length),
                };
            }
            if let Some(held) = &mut self.fighters[index].held {
                held.reach = Some(reach);
            }
        }
        self.aim_the_planted_beams(scene);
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

    fn what_the_planted_beams_reach(&self, scene: &Scene) -> Vec<Reached> {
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
                let boxed = Boxed::of(&device.object(tree, node, scene), center, size * 0.5);
                found.extend(boxed.all_inside(scene, None, effect));
            }
        }
        found
    }

    pub(crate) fn what_the_zones_reach(&self, scene: &Scene) -> Vec<Reached> {
        let mut found = Vec::new();
        for index in 0..self.fighters.len() {
            let Some(held) = &self.fighters[index].held else { continue };
            let trigger = self.anatomy.armory[held.weapon].zone.and_then(|zone| zone.trigger);
            let reach = held.reach.filter(|reach| reach.is_on);
            let (Some(trigger), Some(reach)) = (trigger, reach) else { continue };
            let weapon = held.body();
            let chain: Vec<Local> = trigger.within.into_iter().chain([reach.now]).collect();
            let boxed = Boxed::of(&world(scene, weapon, &chain), trigger.center, trigger.half);
            let reached = boxed.all_inside(scene, Some(index), trigger.effect);
            found.extend(reached.into_iter().filter(|reached| reached.body != weapon));
        }
        found.extend(self.what_the_planted_beams_reach(scene));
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
                body.shove(toward * (seconds * push_per_second), Push::Acceleration);
                body.velocity = Vec3::ZERO;
            }
            Effect::Blows { force, range } => {
                let held = by.and_then(|by| self.fighters[by].held.as_ref());
                let Some(weapon) = held.map(crate::Held::body) else { return };
                let away = scene.bodies[weapon].pose().position - scene.bodies[body].pose().position;
                let share = ((range - away.magnitude()) / range).clamp(0.0, 1.0);
                scene.bodies[body].shove(toward * (force * share), Push::Force);
                if let Some((target, _)) = struck {
                    self.fighters[target].gravity = 0.0;
                }
            }
        }
    }
}
