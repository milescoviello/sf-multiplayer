use sf_maps::{Node, Part, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{distance, turn_vector};
use sf_physics::unity::{Local, from_euler_degrees, pose_rotation, stored_rotation};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Added, ShrinkOverTime, Spin, Stage, local, torque_into_the_velocity};

use crate::anatomy::Anatomy;
use crate::armory::{Armament, Leftover};
use crate::fighter::{Brawl, FIRST_LAYER};
use crate::fighting::Fighting;
use crate::scenes::Shrinks;
use crate::weapon_pick_up::WeaponPickUp;

pub const HOLLOW_LAYER: u8 = 20;
pub const LAYER_OF_LYING_WEAPONS: u8 = 29;
pub const KEPT_LAYERS: [u8; 2] = [HOLLOW_LAYER, LAYER_OF_LYING_WEAPONS];
const TOP_SPIN_IN_THE_AIR: f32 = 100.0;
const DRAG_IN_THE_AIR: f32 = 0.3;
const FREEZE_X: u8 = 2;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toss {
    Falls,
    Drops { layer: Option<u8>, leaps: f32, spins: bool },
    Flies { by: usize, layer: u8, aim: Vec3, spins: bool },
}

impl Toss {
    pub fn thrown_by(by: usize, aim: Vec3, spins: bool) -> Self {
        Self::Flies { by, layer: FIRST_LAYER + by as u8, aim, spins }
    }
}

#[derive(Clone, Debug)]
pub struct Loose {
    pub weapon: usize,
    pub body: BodyId,
    pub pick_up: WeaponPickUp,
    removed_after: Option<f32>,
    tree: Tree,
    pub(crate) added: Added,
    pub(crate) shrinks: Option<ShrinkOverTime>,
    turns_into_its_motion: bool,
    pub(crate) starts_in_the_next_frame: bool,
    papers: i32,
    pub paper: Option<usize>,
    rotor: Option<(usize, Spin)>,
    pub(crate) turn: u64,
}

#[derive(Clone, Debug)]
pub struct Empty {
    pub weapon: usize,
    tree: Tree,
    pub(crate) added: Added,
    leftover: Option<Leftover>,
    pub(crate) shrinks: Option<ShrinkOverTime>,
}

#[derive(Clone, Debug)]
pub(crate) struct Emptied {
    weapon: usize,
    tree: Tree,
    leftover: Option<Leftover>,
    at: Vec3,
    degrees: [f32; 2],
}

impl Emptied {
    pub fn new(
        armament: &Armament,
        (weapon, tree, leftover): (usize, &Tree, Option<Leftover>),
        at: Vec3,
        degrees: [f32; 2],
    ) -> Self {
        let leftover = leftover.map(|own| Leftover { node: own.node - armament.node, ..own });
        Self { weapon, tree: branch(tree, armament.node), leftover, at, degrees }
    }
}

impl Empty {
    pub fn scale(&self) -> Vec3 {
        Vec3::from_array(self.tree.nodes[0].scale)
    }

    pub fn scale_before_it_shrank(&self) -> Option<Vec3> {
        self.shrinks.as_ref().and_then(ShrinkOverTime::scale_before)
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
    pub fn own(&self) -> &Node {
        &self.tree.nodes[0]
    }

    pub fn scale(&self) -> Vec3 {
        Vec3::from_array(self.tree.nodes[0].scale)
    }

    pub fn scale_before_it_shrank(&self) -> Option<Vec3> {
        self.shrinks.as_ref().and_then(ShrinkOverTime::scale_before)
    }

    pub fn rotor(&self) -> Option<Local> {
        self.rotor.as_ref().map(|(node, _)| local(&self.tree.nodes[*node]))
    }

    pub fn bodies(&self) -> impl Iterator<Item = (&str, BodyId)> {
        named(&self.tree, &self.added)
    }

    #[cfg(test)]
    pub(crate) fn nodes(&self) -> &[Node] {
        &self.tree.nodes
    }

    #[cfg(test)]
    pub(crate) fn is_removed_after_a_while(&self) -> bool {
        self.removed_after.is_some()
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

    pub(crate) fn set_layer(&mut self, stage: &mut Stage, layer: u8) {
        for node in 0..self.tree.nodes.len() {
            if self.tree.nodes[node].parts.iter().any(|part| matches!(part, Part::Collider(_))) {
                stage.set_layer(&mut self.tree, &self.added, (node, layer));
            }
        }
    }

    pub(crate) fn enable_the_colliders(&mut self, stage: &mut Stage) {
        let place = self.place(&stage.scene);
        stage.switch_colliders(&mut self.tree, Some(place), &mut self.added, (0, true));
    }

    pub(crate) fn update(&mut self, stage: &mut Stage, seconds: f32) {
        if self.papers > 0 && self.paper.is_none() {
            self.paper = usize::try_from(stage.random.range(0, self.papers)).ok();
        }
        if std::mem::take(&mut self.starts_in_the_next_frame) {
            return;
        }
        if let Some((node, spin)) = &mut self.rotor {
            let own = &mut self.tree.nodes[*node];
            let Quat { x, y, z, w } = spin.turn(local(own).rotation, seconds, None);
            own.rotation = [x, y, z, w];
        }
        if self.turns_into_its_motion {
            let forward = turn_vector(self.place(&stage.scene).rotation, FORWARD);
            let own = &mut stage.scene.bodies[self.body];
            own.twist(torque_into_the_velocity(forward, own.velocity, seconds), Push::Acceleration);
        }
        WeaponPickUp::update(self, stage, seconds);
        self.removed_after.iter_mut().for_each(|left| *left -= seconds);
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
        && scene.layer_of_the_object_hit(shape) != HOLLOW_LAYER
    {
        let lift = UP * seconds * 60.0 * force;
        push(scene, body, lift.map(|part| part / distance(from, hit.point)));
    }
}

pub(crate) fn push(scene: &mut Scene, body: BodyId, by: Vec3) {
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
    let pick_up = parts().find_map(|part| WeaponPickUp::awake(part, place.position))?;
    let un_ending = pick_up.un_ending;
    let removed = parts().find_map(|part| match part {
        Part::RemoveAfter { seconds } => Some(*seconds),
        _ => None,
    });
    Some(Loose {
        weapon,
        body,
        pick_up,
        removed_after: removed.filter(|_| !un_ending),
        tree: tree.clone(),
        added,
        turns_into_its_motion: parts().any(|part| matches!(part, Part::TurnsIntoItsMotion)),
        starts_in_the_next_frame: false,
        papers: 0,
        paper: None,
        rotor: tree.nodes.iter().enumerate().find_map(|(node, own)| Some((node, own.parts.iter().find_map(spin_of)?))),
        turn: stage.next_in_the_order_of_updates(),
        shrinks: None,
    })
}

fn spin_of(part: &Part) -> Option<Spin> {
    let Part::Spin { degrees_per_second, start_seconds, delay, curve } = part else { return None };
    Some(Spin::start(*degrees_per_second, [*start_seconds, *delay], curve))
}

pub(crate) fn lay(
    anatomy: &Anatomy,
    stage: &mut Stage,
    weapon: usize,
    place: &Transform,
    (toss, seconds): (Toss, f32),
) -> Option<Loose> {
    const TUMBLES: f32 = 50.0;
    const THROW_SPEED: f32 = 35.0;
    const LOCKED_AFTER_A_THROW: f32 = 0.5;
    const STAYS_WITH_ITS_OWNER_FOR: f32 = 0.3;
    let mut made = loose(anatomy, stage, weapon, place)?;
    let body = made.body;
    if toss != Toss::Falls {
        stage.stop_constant_forces(body);
    }
    match toss {
        Toss::Falls => {}
        Toss::Drops { layer, leaps, spins } => {
            if let Some(layer) = layer {
                made.set_layer(stage, layer);
                stage.scene.bodies[body].drag = DRAG_IN_THE_AIR;
                (made.pick_up.was_dropped, made.pick_up.since_drop_counter) = (true, STAYS_WITH_ITS_OWNER_FOR);
            }
            kick(&mut stage.scene, body, UP * leaps, if spins { TUMBLES } else { 0.0 });
        }
        Toss::Flies { by, layer, aim, spins } => {
            let spin = if !spins {
                0.0
            } else if aim.z < 0.0 {
                -TUMBLES
            } else {
                TUMBLES
            };
            kick(&mut stage.scene, body, aim * THROW_SPEED, spin);
            stage.scene.bodies[body].drag = DRAG_IN_THE_AIR;
            made.set_layer(stage, layer);
            made.pick_up.throw(by, seconds);
            made.pick_up.cant_be_pickled_up_for = LOCKED_AFTER_A_THROW;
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

fn lay_empty(
    stage: &mut Stage,
    Emptied { weapon, mut tree, leftover, at, degrees: [y, z] }: Emptied,
) -> Option<(BodyId, Empty)> {
    const TUMBLES: f32 = 20.0;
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
        let (body, empty) = lay_empty(stage, Emptied::new(armament, own, at, degrees))?;
        self.empties.insert(body, empty);
        Some(body)
    }

    pub fn lay(&mut self, stage: &mut Stage, weapon: usize, at: Vec3, rotation: Quat, toss: Toss) -> Option<BodyId> {
        let made = lay(&self.anatomy, stage, weapon, &Transform { position: at, rotation }, (toss, self.delta_time))?;
        let body = made.body;
        self.loose.insert(body, made);
        self.insert_into_black_hole(&stage.scene, body);
        Some(body)
    }

    pub fn drop_from_the_sky(&mut self, stage: &mut Stage, weapon: usize, at: Vec3, rotation: Quat) -> Option<BodyId> {
        let body = self.lay(stage, weapon, at, rotation, Toss::Falls)?;
        self.loose.get_mut(&body)?.starts_in_the_next_frame = true;
        Some(body)
    }

    pub fn change_to_present(&mut self, stage: &mut Stage, body: BodyId) {
        const TURNS_ONLY_AROUND_X: u8 = 98;
        let Some((loose, present)) = self.loose.get_mut(&body).zip(self.anatomy.makes.present.as_ref()) else { return };
        let place = loose.place(&stage.scene);
        stage.stop_constant_forces(body);
        stage.set_constraints(&loose.tree, place, &loose.added, (0, TURNS_ONLY_AROUND_X));
        stage.hang_in_place_of_everything_below((&mut loose.tree, place), &mut loose.added, present);
        let papers = present.nodes.iter().flat_map(|node| &node.parts).find_map(|part| match part {
            Part::RandomMaterial { possible_materials } => Some(*possible_materials),
            _ => None,
        });
        loose.papers = papers.unwrap_or_default();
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

    pub(crate) fn shrink_the_loose(&mut self, stage: &mut Stage, body: BodyId, seconds: f32) {
        let loose = self.loose.get_mut(&body).map(|own| (&mut own.shrinks, &mut own.tree, &own.added));
        let empty = self.empties.get_mut(&body).map(|own| (&mut own.shrinks, &mut own.tree, &own.added));
        let Some((Some(shrinks), tree, added)) = loose.or(empty) else { return };
        let scale = shrinks.shrink(Vec3::from_array(tree.nodes[0].scale), seconds);
        stage.stretch(tree, Some(stage.scene.place_of_the_object(body)), added, (0, scale));
        if shrinks.is_gone() {
            self.vanishing.push(Shrinks::Loose(body));
        }
    }

    pub(crate) fn pass_the_loose(&mut self, stage: &mut Stage, seconds: f32) {
        for empty in self.empties.values_mut() {
            let Empty { tree, added, leftover, .. } = empty;
            Leftover::pass(leftover, tree, added, stage, seconds);
        }
        let is_over = |loose: &&Loose| loose.removed_after.is_some_and(|left| left < 0.0);
        let gone: Vec<BodyId> = self.loose.values().filter(is_over).map(|loose| loose.body).collect();
        for body in gone {
            self.take_away(stage, body);
        }
    }

    pub(crate) fn lay_down_what_was_emptied(&mut self, stage: &mut Stage, player: usize) {
        let fighter = &mut self.fighters[player];
        let Some((emptied, put_away)) = fighter.emptied.take() else { return };
        self.empties.extend(lay_empty(stage, emptied));
        Fighting::switch_off(fighter, stage, put_away);
    }

    pub(crate) fn lay_down_what_was_tossed(&mut self, stage: &mut Stage) {
        for body in std::mem::take(&mut self.taken) {
            self.take_away(stage, body);
        }
        let tossed = self.fighters.iter_mut().filter_map(|fighter| fighter.tossed.take());
        for loose in tossed.collect::<Vec<_>>() {
            self.insert_into_black_hole(&stage.scene, loose.body);
            self.loose.insert(loose.body, loose);
        }
    }
}
