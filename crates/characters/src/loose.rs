use sf_maps::{Node, Part, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{distance, length, turn_vector};
use sf_physics::unity::{from_euler_degrees, stored_rotation};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Added, Stage, twist_into_the_motion};

use crate::anatomy::{Anatomy, Limb};
use crate::fighter::{Brawl, Event, FIRST_LAYER, Means, Piece, PushKind};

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
    is_solid: bool,
    turns_into_its_motion: bool,
}

impl Loose {
    pub fn is_thrown(&self) -> bool {
        self.is_flying || self.can_hurt
    }

    fn can_be_taken(&self) -> bool {
        const READY_AFTER: f32 = 0.3;
        self.age > READY_AFTER && self.locked_for < 0.0 && self.asked_for <= 0.0
    }

    fn place(&self, scene: &Scene) -> Transform {
        let Transform { position, rotation } = scene.bodies[self.body].pose();
        Transform { position, rotation: stored_rotation(rotation) }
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
            own.twist(twist_into_the_motion(forward, own.velocity, seconds), Push::Acceleration);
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
        self.hover(&mut stage.scene, seconds);
    }

    fn hover(&self, scene: &mut Scene, seconds: f32) {
        const HOVERS_WITHIN: f32 = 1.0;
        const PASSED_BY_RAYS: u8 = 2;
        if self.hover_force == 0.0 {
            return;
        }
        let from = scene.bodies[self.body].pose().position;
        let below = scene.nearest_on_a_ray(from, -UP, HOVERS_WITHIN, |shape| shape.layer != PASSED_BY_RAYS);
        if let Some((shape, hit)) = below
            && scene.shapes[shape].layer != HOLLOW_LAYER
        {
            let lift = UP * seconds * 60.0 * self.hover_force;
            push(scene, self.body, lift.map(|part| part / distance(from, hit.point)));
        }
    }
}

fn push(scene: &mut Scene, body: BodyId, by: Vec3) {
    scene.bodies[body].shove(by, Push::Acceleration);
}

fn kick(scene: &mut Scene, body: BodyId, by: Vec3, spin: f32) {
    let body = &mut scene.bodies[body];
    body.shove(by, Push::Velocity);
    body.spin += vec3(spin, 0.0, 0.0);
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

pub(crate) fn lay_empty(stage: &mut Stage, tree: &Tree, top: usize, at: Vec3, [y, z]: [f32; 2]) -> Option<BodyId> {
    const TUMBLES: f32 = 20.0;
    let mut tree = branch(tree, top);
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
    Some(body)
}

impl Brawl {
    pub fn lay_empty(&mut self, stage: &mut Stage, weapon: usize, at: Vec3, degrees: [f32; 2]) -> Option<BodyId> {
        let armament = self.anatomy.armory.get(weapon)?;
        let body = lay_empty(stage, &armament.tree, armament.node, at, degrees)?;
        self.empties.insert(body, weapon);
        Some(body)
    }

    pub fn lay(&mut self, stage: &mut Stage, weapon: usize, at: Vec3, rotation: Quat, toss: Toss) -> Option<BodyId> {
        let made = lay(&self.anatomy, stage, weapon, &Transform { position: at, rotation }, toss)?;
        let body = made.body;
        self.loose.insert(body, made);
        Some(body)
    }

    pub(crate) fn turn_the_empties_upright(&self, scene: &mut Scene) {
        for (body, weapon) in &self.empties {
            if let Some(upright) = &self.anatomy.armory[*weapon].upright {
                let rotation = stored_rotation(scene.bodies[*body].pose().rotation);
                scene.bodies[*body].twist(upright.torque(rotation), Push::Acceleration);
            }
        }
    }

    pub fn take_away(&mut self, stage: &mut Stage, body: BodyId) {
        if self.loose.remove(&body).is_some() || self.empties.remove(&body).is_some() {
            stage.remove(body);
        }
    }

    pub(crate) fn pass_the_loose(&mut self, stage: &mut Stage, seconds: f32) {
        for loose in self.loose.values_mut() {
            loose.pass(stage, seconds);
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

    pub(crate) fn reach_for(&mut self, index: usize, body: BodyId) {
        const ASKS_AGAIN_AFTER: f32 = 0.5;
        let fighter = &mut self.fighters[index];
        if fighter.is_dead || fighter.is_moved_elsewhere() || fighter.held.is_some() {
            return;
        }
        if let Some(loose) = self.loose.get_mut(&body).filter(|loose| loose.can_be_taken()) {
            loose.asked_for = ASKS_AGAIN_AFTER;
            fighter.events.push(Event::Reached { loose: body, weapon: loose.weapon });
            if self.hands_weapons_over {
                fighter.take(loose.weapon);
                self.taken.extend((!loose.stays_when_taken).then_some(body));
            }
        }
    }

    pub(crate) fn hit_with_the_loose(&mut self, stage: &mut Stage, body: BodyId, other: Option<BodyId>, rush: Vec3) {
        const LEAST_SPEED: f32 = 20.0;
        const SPARED_FOR: f32 = 0.2;
        const DAMAGE: f32 = 55.0;
        const SHAKE: f32 = 0.1;
        const SOFTENED_BY: f32 = 20.0;
        let Some(loose) = self.loose.get_mut(&body) else { return };
        let struck = other.map(|other| self.owners.get(&other).copied());
        if let Some(struck) = struck
            && loose.can_hurt
            && rush.magnitude() > LEAST_SPEED
        {
            if let Some((thrower, (target, piece))) = loose.thrower.zip(struck) {
                if thrower == target && loose.since_throw < SPARED_FOR {
                    return;
                }
                self.throw_hits(stage, thrower, (target, piece), DAMAGE, rush);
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

    fn throw_hits(&mut self, stage: &mut Stage, by: usize, (target, piece): (usize, Piece), damage: f32, rush: Vec3) {
        const PUSH: f32 = 50.0;
        const TORSO_PUSH: f32 = 80.0;
        let toward = rush * (1.0 / rush.magnitude());
        let limb = match piece {
            Piece::Limb(limb) => limb,
            Piece::Weapon => {
                self.hurt_the_weapon_of(stage, target, damage);
                Limb::Torso
            }
        };
        if self.fighters[by].is_moved_elsewhere() {
            return;
        }
        self.wound(by, target, damage * self.anatomy.softness[limb as usize], Means::Throw, None);
        for (pushed, force) in [(limb, PUSH), (Limb::Torso, TORSO_PUSH)] {
            let force = toward * force;
            self.fighters[target].push(&mut stage.scene, pushed, force, PushKind::VelocityChange);
            let kind = PushKind::VelocityChange;
            self.fighters[by].events.push(Event::Pushed { fighter: target, limb, force, kind });
        }
    }
}
