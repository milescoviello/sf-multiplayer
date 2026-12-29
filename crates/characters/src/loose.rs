use sf_maps::{Node, Part, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{distance, length, turn_vector};
use sf_physics::unity::{from_euler_degrees, pose_rotation, stored_rotation};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Added, ShrinkOverTime, Stage, torque_into_the_velocity};

use crate::anatomy::Anatomy;
use crate::armory::{Armament, Leftover};
use crate::body_part::{BodyPart, Wound};
use crate::fighter::{Brawl, Event, FIRST_LAYER, Piece, PushKind};
use crate::fighting::Fighting;
use crate::health_handler::DamageType;

pub const HOLLOW_LAYER: u8 = 20;
pub const LAYER_OF_LYING_WEAPONS: u8 = 29;
const TOP_SPIN_IN_THE_AIR: f32 = 100.0;
const DRAG_IN_THE_AIR: f32 = 0.3;
const FREEZE_X: u8 = 2;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toss {
    Falls,
    Drops { by: Option<usize>, leaps: f32, spins: bool },
    Flies { by: usize, aim: Vec3 },
}

#[derive(Clone, Debug)]
pub struct Loose {
    pub weapon: usize,
    pub body: BodyId,
    pub stays_when_taken: bool,
    hover_force: f32,
    left: f32,
    age: f32,
    locked_for: f32,
    asked_for: f32,
    since_drop: Option<f32>,
    since_throw: f32,
    thrower: Option<usize>,
    is_flying: bool,
    can_hurt: bool,
    starts_at: Vec3,
    tree: Tree,
    added: Added,
    pub(crate) shrinks: Option<ShrinkOverTime>,
    is_solid: bool,
    turns_into_its_motion: bool,
    pub(crate) starts_in_the_next_frame: bool,
}

#[derive(Clone, Debug)]
pub struct Empty {
    pub weapon: usize,
    tree: Tree,
    added: Added,
    leftover: Option<Leftover>,
    pub(crate) shrinks: Option<ShrinkOverTime>,
}

impl Empty {
    pub fn scale(&self) -> Vec3 {
        Vec3::from_array(self.tree.nodes[0].scale)
    }

    pub fn bodies(&self) -> impl Iterator<Item = (&str, BodyId)> {
        named(&self.tree, &self.added)
    }
}

fn named<'a>(tree: &'a Tree, added: &'a Added) -> impl Iterator<Item = (&'a str, BodyId)> {
    tree.nodes.iter().zip(&added.bodies).filter_map(|(node, body)| Some((node.name.as_ref(), (*body)?)))
}

impl Leftover {
    pub(crate) fn pass(own: &mut Option<Self>, tree: &mut Tree, added: &mut Added, stage: &mut Stage, seconds: f32) {
        let Some(Self { node, hover_force, seconds_left }) = own else { return };
        let Some(body) = added.bodies[*node] else { return };
        hover(&mut stage.scene, body, *hover_force, seconds);
        *seconds_left -= seconds;
        if *seconds_left < 0.0 {
            tree.nodes[*node].active = false;
            added.bodies[*node] = None;
            stage.remove(body);
            *own = None;
        }
    }
}

impl Loose {
    pub fn scale(&self) -> Vec3 {
        Vec3::from_array(self.tree.nodes[0].scale)
    }

    pub fn bodies(&self) -> impl Iterator<Item = (&str, BodyId)> {
        named(&self.tree, &self.added)
    }

    pub fn is_thrown(&self) -> bool {
        self.is_flying || self.can_hurt
    }

    fn can_be_taken(&self) -> bool {
        const READY_AFTER: f32 = 0.3;
        self.age > READY_AFTER && self.locked_for < 0.0 && self.asked_for <= 0.0
    }

    fn place(&self, scene: &Scene) -> Transform {
        scene.place_of_the_object(self.body)
    }

    pub(crate) fn shift(&self, stage: &mut Stage, by: Vec3) {
        let place = self.place(&stage.scene);
        let there = Transform { position: place.position + by, ..place };
        let pose = stage.scene.bodies[self.body].pose();
        stage.scene.place(self.body, &Transform { rotation: pose_rotation(pose.rotation), ..there });
        stage.move_colliders(&self.tree, there, &self.added, 0);
    }

    fn set_layer(&mut self, stage: &mut Stage, layer: u8) {
        for node in 0..self.tree.nodes.len() {
            if self.tree.nodes[node].parts.iter().any(|part| matches!(part, Part::Collider(_))) {
                stage.set_layer(&mut self.tree, &self.added, (node, layer));
            }
        }
    }

    fn pass(&mut self, stage: &mut Stage, seconds: f32) {
        const SOLID_AFTER: f32 = 0.3;
        const PULLED_BACK_BY: f32 = 5000.0;
        const OWN_FOR: f32 = 0.3;
        const HARMLESS_BELOW: f32 = 10.0;
        let body = self.body;
        if self.turns_into_its_motion {
            let forward = turn_vector(self.place(&stage.scene).rotation, FORWARD);
            let own = &mut stage.scene.bodies[body];
            own.twist(torque_into_the_velocity(forward, own.velocity, seconds), Push::Acceleration);
        }
        if self.stays_when_taken {
            let away = self.starts_at - stage.scene.bodies[body].pose().position;
            push(&mut stage.scene, body, away * seconds * PULLED_BACK_BY);
        }
        if self.since_drop.is_none() && !self.can_hurt && !self.is_flying {
            self.locked_for -= seconds;
        }
        self.asked_for -= seconds;
        self.since_throw += seconds;
        if let Some(since) = &mut self.since_drop {
            *since += seconds;
            if *since > OWN_FOR {
                self.since_drop = None;
                self.set_layer(stage, LAYER_OF_LYING_WEAPONS);
            }
        }
        if self.can_hurt && length(stage.scene.bodies[body].velocity) < HARMLESS_BELOW {
            self.set_layer(stage, LAYER_OF_LYING_WEAPONS);
            self.can_hurt = false;
        }
        if self.age > SOLID_AFTER && !self.is_solid {
            self.is_solid = true;
            let place = self.place(&stage.scene);
            stage.switch_colliders(&mut self.tree, Some(place), &mut self.added, (0, true));
        }
        self.age += seconds;
        self.left -= seconds;
        hover(&mut stage.scene, self.body, self.hover_force, seconds);
    }
}

pub(crate) fn hover(scene: &mut Scene, body: BodyId, force: f32, seconds: f32) {
    const HOVERS_WITHIN: f32 = 1.0;
    const PASSED_BY_RAYS: u8 = 2;
    if force == 0.0 {
        return;
    }
    let from = scene.place_of_the_object(body).position;
    let below = scene.nearest_on_a_ray(from, -UP, HOVERS_WITHIN, |shape| shape.layer != PASSED_BY_RAYS);
    if let Some((shape, hit)) = below
        && scene.shapes[shape].layer != HOLLOW_LAYER
    {
        let lift = UP * seconds * 60.0 * force;
        push(scene, body, lift.map(|part| part / distance(from, hit.point)));
    }
}

fn push(scene: &mut Scene, body: BodyId, by: Vec3) {
    scene.bodies[body].shove(by, Push::Acceleration);
}

fn kick(scene: &mut Scene, body: BodyId, by: Vec3, spin: f32) {
    let body = &mut scene.bodies[body];
    body.shove(by, Push::Velocity);
    body.twist(vec3(spin, 0.0, 0.0), Push::Velocity);
    body.top_spin = TOP_SPIN_IN_THE_AIR;
}

fn loose(anatomy: &Anatomy, stage: &mut Stage, weapon: usize, place: &Transform) -> Option<Loose> {
    let tree = anatomy.armory.get(weapon)?.drop.as_ref()?;
    let added = stage.load(tree, Some(*place));
    let body = added.bodies.iter().copied().flatten().next()?;
    let parts = || tree.nodes.iter().flat_map(|node| &node.parts);
    let (hover_force, stays_when_taken) = parts().find_map(|part| match part {
        Part::WeaponPickup { up_force, unending, .. } => Some((*up_force, *unending)),
        _ => None,
    })?;
    let removed = parts().find_map(|part| match part {
        Part::RemoveAfter { seconds } => Some(*seconds),
        _ => None,
    });
    Some(Loose {
        weapon,
        body,
        stays_when_taken,
        hover_force,
        left: removed.filter(|_| !stays_when_taken).unwrap_or(f32::INFINITY),
        age: 0.0,
        locked_for: 1.0,
        asked_for: 0.0,
        since_drop: None,
        since_throw: 0.0,
        thrower: None,
        is_flying: false,
        can_hurt: false,
        starts_at: place.position,
        tree: tree.clone(),
        added,
        is_solid: false,
        turns_into_its_motion: parts().any(|part| matches!(part, Part::TurnsIntoItsMotion)),
        starts_in_the_next_frame: false,
        shrinks: None,
    })
}

pub(crate) fn lay(anatomy: &Anatomy, stage: &mut Stage, weapon: usize, place: &Transform, toss: Toss) -> Option<Loose> {
    const TUMBLES: f32 = 50.0;
    const THROW_SPEED: f32 = 35.0;
    const LOCKED_AFTER_A_THROW: f32 = 0.5;
    let mut made = loose(anatomy, stage, weapon, place)?;
    let body = made.body;
    if toss != Toss::Falls {
        stage.stop_constant_forces(body);
    }
    match toss {
        Toss::Falls => {}
        Toss::Drops { by, leaps, spins } => {
            if let Some(by) = by {
                made.set_layer(stage, FIRST_LAYER + by as u8);
                stage.scene.bodies[body].drag = DRAG_IN_THE_AIR;
                made.since_drop = Some(0.0);
            }
            kick(&mut stage.scene, body, UP * leaps, if spins { TUMBLES } else { 0.0 });
        }
        Toss::Flies { by, aim } => {
            let tumbles = anatomy.armory[weapon].settings.spins_when_thrown;
            let spin = if !tumbles {
                0.0
            } else if aim.z < 0.0 {
                -TUMBLES
            } else {
                TUMBLES
            };
            kick(&mut stage.scene, body, aim * THROW_SPEED, spin);
            stage.scene.bodies[body].drag = DRAG_IN_THE_AIR;
            made.set_layer(stage, FIRST_LAYER + by as u8);
            (made.thrower, made.locked_for) = (Some(by), LOCKED_AFTER_A_THROW);
            (made.is_flying, made.can_hurt) = (true, true);
        }
    }
    Some(made)
}

fn branch(tree: &Tree, top: usize) -> Tree {
    let mut kept: Vec<usize> = vec![top];
    for (node, own) in tree.nodes.iter().enumerate().skip(top + 1) {
        if own.parent.is_some_and(|parent| kept.contains(&(parent as usize))) {
            kept.push(node);
        }
    }
    let nodes = kept.iter().map(|node| {
        let own = tree.nodes[*node].clone();
        let parent = own.parent.and_then(|parent| kept.iter().position(|kept| *kept == parent as usize));
        Node { parent: parent.map(|parent| parent as u32), ..own }
    });
    Tree { name: tree.name.clone(), nodes: nodes.collect() }
}

pub(crate) fn lay_empty(
    stage: &mut Stage,
    armament: &Armament,
    (weapon, tree, leftover): (usize, &Tree, Option<Leftover>),
    at: Vec3,
    [y, z]: [f32; 2],
) -> Option<(BodyId, Empty)> {
    const TUMBLES: f32 = 20.0;
    let mut tree = branch(tree, armament.node);
    let leftover = leftover.map(|own| Leftover { node: own.node - armament.node, ..own });
    let place = Transform { position: at, rotation: stored_rotation(from_euler_degrees([0.0, y, z])) };
    let mut added = stage.load(&tree, Some(place));
    let body = added.bodies.first().copied().flatten()?;
    let own = &mut stage.scene.bodies[body];
    (own.drag, own.spin_drag, own.gravity) = (0.0, 0.0, true);
    stage.set_constraints(&tree, place, &added, (0, FREEZE_X));
    stage.switch_colliders(&mut tree, Some(place), &mut added, (0, false));
    let top_spin = tree.nodes[0].parts.iter().find_map(|part| match part {
        Part::MaxAngularVelocity { radians_per_second } => Some(*radians_per_second),
        _ => None,
    });
    kick(&mut stage.scene, body, Vec3::ZERO, TUMBLES);
    stage.scene.bodies[body].top_spin = top_spin.unwrap_or(TOP_SPIN_IN_THE_AIR);
    Some((body, Empty { weapon, tree, added, leftover, shrinks: None }))
}

impl Brawl {
    pub fn lay_empty(&mut self, stage: &mut Stage, weapon: usize, at: Vec3, degrees: [f32; 2]) -> Option<BodyId> {
        let armament = self.anatomy.armory.get(weapon)?;
        let own = (weapon, &armament.tree, armament.leftover);
        let (body, empty) = lay_empty(stage, armament, own, at, degrees)?;
        self.empties.insert(body, empty);
        Some(body)
    }

    pub fn lay(&mut self, stage: &mut Stage, weapon: usize, at: Vec3, rotation: Quat, toss: Toss) -> Option<BodyId> {
        let made = lay(&self.anatomy, stage, weapon, &Transform { position: at, rotation }, toss)?;
        let body = made.body;
        self.loose.insert(body, made);
        Some(body)
    }

    pub(crate) fn turn_the_empties_upright(&self, scene: &mut Scene) {
        for (body, empty) in &self.empties {
            if let Some(upright) = &self.anatomy.armory[empty.weapon].upright {
                let followed = || stored_rotation(scene.bodies[*body].pose().rotation);
                let rotation = scene.stored_places.get(body).map_or_else(followed, |place| place.rotation);
                scene.bodies[*body].twist(upright.torque(rotation), Push::Acceleration);
            }
        }
    }

    pub fn take_away(&mut self, stage: &mut Stage, body: BodyId) {
        let loose = self.loose.remove(&body).map(|loose| (loose.tree, loose.added));
        let empty = self.empties.remove(&body).map(|empty| (empty.tree, empty.added));
        for (tree, added) in loose.into_iter().chain(empty) {
            stage.switch_off(&tree, &added);
        }
    }

    fn shrink_the_loose(&mut self, stage: &mut Stage, seconds: f32) {
        let mut gone = Vec::new();
        let loose = self.loose.iter_mut().map(|(body, own)| (*body, &mut own.shrinks, &mut own.tree, &own.added));
        let empties = self.empties.iter_mut().map(|(body, own)| (*body, &mut own.shrinks, &mut own.tree, &own.added));
        for (body, shrinks, tree, added) in loose.chain(empties) {
            let Some(shrinks) = shrinks else { continue };
            let scale = shrinks.shrink(Vec3::from_array(tree.nodes[0].scale), seconds);
            stage.stretch(tree, Some(stage.scene.place_of_the_object(body)), added, (0, scale));
            gone.extend(shrinks.is_gone().then_some(body));
        }
        for body in gone {
            self.take_away(stage, body);
        }
    }

    pub(crate) fn pass_the_loose(&mut self, stage: &mut Stage, seconds: f32) {
        self.shrink_the_loose(stage, seconds);
        for loose in self.loose.values_mut() {
            if !std::mem::take(&mut loose.starts_in_the_next_frame) {
                loose.pass(stage, seconds);
            }
        }
        for empty in self.empties.values_mut() {
            let Empty { tree, added, leftover, .. } = empty;
            Leftover::pass(leftover, tree, added, stage, seconds);
        }
        let gone: Vec<BodyId> = self.loose.values().filter(|loose| loose.left < 0.0).map(|loose| loose.body).collect();
        for body in gone {
            self.take_away(stage, body);
        }
    }

    pub(crate) fn lay_down_what_was_tossed(&mut self, stage: &mut Stage) {
        for body in std::mem::take(&mut self.taken) {
            self.take_away(stage, body);
        }
        self.empties.extend(self.fighters.iter_mut().filter_map(|fighter| fighter.emptied.take()));
        let tossed = self.fighters.iter_mut().filter_map(|fighter| fighter.tossed.take());
        self.loose.extend(tossed.map(|loose| (loose.body, loose)));
    }

    pub(crate) fn reach_for(&mut self, stage: &mut Stage, index: usize, body: BodyId) {
        const ASKS_AGAIN_AFTER: f32 = 0.5;
        let fighter = &mut self.fighters[index];
        if fighter.info.is_dead || fighter.is_moved_elsewhere() || fighter.held.is_some() {
            return;
        }
        if let Some(loose) = self.loose.get_mut(&body).filter(|loose| loose.can_be_taken()) {
            loose.asked_for = ASKS_AGAIN_AFTER;
            fighter.events.push(Event::Reached { loose: body, weapon: loose.weapon });
            if !self.is_network_match {
                Fighting::pick_up_weapon(fighter, &self.anatomy, stage, loose.weapon);
                Fighting::grab_weapon(fighter, &self.anatomy, stage, stage.scene.settings.step_seconds);
                fighter.held.iter_mut().for_each(|held| held.waits_for_the_next_frame = true);
                self.taken.extend((!loose.stays_when_taken).then_some(body));
            }
        }
    }

    pub(crate) fn hit_with_the_loose(&mut self, stage: &mut Stage, body: BodyId, other: Option<BodyId>, rush: Vec3) {
        const LEAST_SPEED: f32 = 20.0;
        const SPARED_FOR: f32 = 0.2;
        const SHAKE: f32 = 0.1;
        const SOFTENED_BY: f32 = 20.0;
        let Some(loose) = self.loose.get_mut(&body) else { return };
        if let Some(other) = other
            && loose.can_hurt
            && rush.magnitude() > LEAST_SPEED
        {
            if let Some(thrower) = loose.thrower {
                let is_the_thrower = self.owners.get(&other).is_some_and(|(target, _)| *target == thrower);
                if is_the_thrower && loose.since_throw < SPARED_FOR && self.body_part(other).is_some() {
                    return;
                }
                self.throw_hits(stage, thrower, (body, other), rush);
            }
            if let Some(loose) = self.loose.get_mut(&body) {
                loose.can_hurt = false;
            }
        }
        if let Some(loose) = self.loose.get_mut(&body)
            && std::mem::take(&mut loose.is_flying)
        {
            loose.set_layer(stage, LAYER_OF_LYING_WEAPONS);
        }
        self.shakes.push((rush * SHAKE).map(|part| part / SOFTENED_BY));
    }

    fn throw_hits(&mut self, stage: &mut Stage, thrower: usize, (thrown, other): (BodyId, BodyId), rush: Vec3) {
        const DAMAGE: f32 = 55.0;
        const PUSH: f32 = 50.0;
        const TORSO_PUSH: f32 = 80.0;
        let Some((owner, part)) = self.body_part(other) else { return };
        let is_gun = part.is_gun;
        let position = stage.scene.place_of_the_object(thrown).position;
        let wound = || Wound { damage: DAMAGE, position, direction: rush, damager: Some(thrower) };
        BodyPart::take_damage_with_particle(self, stage, other, wound(), DamageType::Other);
        let Some(torso) = self.torso_of(owner) else { return };
        if is_gun {
            BodyPart::take_damage_with_particle(self, stage, torso, wound(), DamageType::Other);
        }
        let toward = rush * (1.0 / rush.magnitude());
        let pushes = [(other, toward * PUSH), (torso, toward * TORSO_PUSH)];
        if self.is_network_match {
            let limb = match self.owners.get(&other) {
                Some((target, Piece::Limb(limb))) => Some((*target, *limb)),
                _ => None,
            };
            let Some((fighter, limb)) = limb.filter(|_| self.fighters[thrower].controller.has_control) else { return };
            let kind = PushKind::VelocityChange;
            let told = pushes.map(|(_, force)| Event::Pushed { fighter, limb, force, kind });
            self.fighters[thrower].events.extend(told);
        }
        for (body, force) in pushes {
            if stage.scene.is_here(body) {
                stage.scene.bodies[body].shove(force, Push::Velocity);
            }
        }
    }
}
