use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::body::{Body, Locks};
use crate::bounds::{self, Bounds};
use crate::boxes;
use crate::capsule::{self, Capsule};
use crate::constraint::{Arithmetic, Constraint, Motion, Mover, Rates};
use crate::friction::{self, Held, Patch, Surface};
use crate::groups::{Groups, Hold, Ids, Link};
use crate::hull::Solid;
use crate::joint::Joint;
use crate::manifold::{Contact, Manifold};
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::merge::{Point, merged};
use crate::population::{JointId, ShapeId};
use crate::projection;
use crate::round;
use crate::rounds::{Bodies, in_rounds};
use crate::rows::Rows;
use crate::sleep::Moving;
use crate::solids;
use crate::sweep::{Changes, Sweep};
use crate::unity::{Local, Object};

pub type BodyId = usize;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub gravity: Vec3,
    pub step_seconds: f32,
    pub bounce_threshold: f32,
    pub sleep_threshold: f32,
    pub contact_offset: f32,
    pub position_iterations: u8,
    pub velocity_iterations: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            gravity: vec3(0.0, -20.0, 0.0),
            step_seconds: 1.0 / 60.0,
            bounce_threshold: 2.0,
            sleep_threshold: 0.005,
            contact_offset: 0.01,
            position_iterations: 6,
            velocity_iterations: 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Sphere { radius: f32 },
    Capsule(Capsule),
    Box { half: Vec3 },
    Hull(Arc<Solid>),
}

impl Form {
    fn rank(&self) -> u8 {
        match self {
            Self::Sphere { .. } => 0,
            Self::Capsule(_) => 1,
            Self::Box { .. } => 2,
            Self::Hull(_) => 3,
        }
    }

    pub(crate) fn middle_and_half(&self, place: &Transform) -> (Vec3, Vec3) {
        let (center, reach) = match self {
            Self::Sphere { radius } => (place.position, vec3(*radius, *radius, *radius)),
            Self::Capsule(capsule) => (place.position, bounds::reach_of_capsule(place, *capsule)),
            Self::Box { half } => (place.position, bounds::reach_of_box(place, *half)),
            Self::Hull(solid) => bounds::around_hull(place, solid),
        };
        bounds::middle_and_half(center, reach)
    }

    pub(crate) fn bounds(&self, place: &Transform, contact_offset: f32) -> Bounds {
        match self {
            Self::Sphere { radius } => Bounds::of_sphere(place.position, *radius, contact_offset),
            Self::Capsule(capsule) => Bounds::of_capsule(place, *capsule, contact_offset),
            Self::Box { half } => Bounds::of_box(place, *half, contact_offset),
            Self::Hull(solid) => Bounds::of_hull(place, solid, contact_offset),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub body: Option<BodyId>,
    pub layer: u8,
    pub place: Transform,
    pub form: Form,
    pub surface: Surface,
}

#[derive(Clone, Default)]
pub(crate) struct Pair {
    pub(crate) id: usize,
    pub(crate) born: u64,
    uncounted_by: Option<BodyId>,
    manifold: Manifold,
    turn: usize,
    patches: Vec<Patch>,
    pub(crate) contacts: Vec<Contact>,
}

#[derive(Clone)]
pub struct Scene {
    pub settings: Settings,
    pub layers_met: [u32; 32],
    pub bodies: Vec<Body>,
    pub parents: BTreeMap<BodyId, Object>,
    pub stored_places: BTreeMap<BodyId, Local>,
    pub shapes: Vec<Shape>,
    pub joints: Vec<Joint>,
    pub(crate) joint_ids: Vec<JointId>,
    pub(crate) joints_made: usize,
    pub(crate) pulls: BTreeMap<JointId, f32>,
    pub(crate) pairs: BTreeMap<(usize, usize), Pair>,
    pub(crate) pair_ids: Ids,
    pub(crate) body_ids: Ids,
    pub(crate) shape_ids: Ids,
    pub(crate) sweep: Sweep,
    pub(crate) groups: Groups,
    pub(crate) new_links: Vec<(JointId, Bodies)>,
    pub(crate) held_pairs: Vec<Key>,
    pub(crate) uncounted: Vec<(Key, BodyId)>,
    pub(crate) new_shapes: Vec<ShapeId>,
    pub(crate) gone_bodies: BTreeSet<BodyId>,
    pub(crate) gone_shapes: BTreeSet<ShapeId>,
    pub(crate) leaving_bodies: Vec<BodyId>,
    pub(crate) leaving_shapes: Vec<ShapeId>,
    pub(crate) lost: Vec<Hold>,
    parted: Vec<[BodyId; 2]>,
    pub(crate) met_early: Vec<(ShapeId, ShapeId)>,
    pairs_made: u64,
}

type Key = (ShapeId, ShapeId);

struct Touching<'a> {
    turn: usize,
    keys: Vec<Key>,
    owners: Bodies,
    bodies: Bodies,
    sides: [&'a Mover; 2],
    points: Vec<Point>,
    patches: &'a [Patch],
}

enum Task {
    Contact(Vec<Key>, Constraint, Vec<Patch>),
    Joint(Rows, usize),
}

impl Task {
    fn bodies(&self) -> Bodies {
        match self {
            Self::Contact(_, constraint, _) => constraint.bodies,
            Self::Joint(rows, _) => rows.bodies,
        }
    }

    fn solve(&mut self, a: &mut Motion, b: &mut Motion, with_friction: bool) {
        match self {
            Self::Contact(_, constraint, _) => constraint.solve(a, b, with_friction),
            Self::Joint(rows, _) => rows.solve(a, b),
        }
    }

    fn drop_bias(&mut self) {
        match self {
            Self::Contact(_, constraint, _) => constraint.drop_bias(),
            Self::Joint(rows, _) => rows.drop_bias(),
        }
    }
}

const BATCH: usize = 4;
const MOST_IN_ONE: usize = 64;
const UNMOVED: Mat33 = Mat33 { columns: [Vec3::ZERO; 3] };
const LENGTH_SCALE: f32 = 1.0;
const FRICTION_ITERATIONS: u8 = 3;

impl Scene {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            layers_met: [u32::MAX; 32],
            bodies: vec![],
            parents: BTreeMap::new(),
            stored_places: BTreeMap::new(),
            shapes: vec![],
            joints: vec![],
            joint_ids: vec![],
            joints_made: 0,
            pulls: BTreeMap::new(),
            pairs: BTreeMap::new(),
            pair_ids: Ids::default(),
            body_ids: Ids::default(),
            shape_ids: Ids::default(),
            sweep: Sweep::default(),
            groups: Groups::default(),
            new_links: vec![],
            held_pairs: vec![],
            uncounted: vec![],
            new_shapes: vec![],
            gone_bodies: BTreeSet::new(),
            gone_shapes: BTreeSet::new(),
            leaving_bodies: vec![],
            leaving_shapes: vec![],
            lost: vec![],
            parted: vec![],
            met_early: vec![],
            pairs_made: 0,
        }
    }

    pub fn contacts(&self) -> impl Iterator<Item = ((usize, usize), &Contact)> {
        self.pairs.iter().flat_map(|(shapes, pair)| pair.contacts.iter().map(|contact| (*shapes, contact)))
    }

    /// Unity reports collisions in the order of the engine's pair numbers, and only the first hit of a fist counts.
    pub fn touches(&self) -> Vec<((usize, usize), &[Contact])> {
        let mut found: Vec<_> = self.pairs.iter().filter(|(_, pair)| !pair.contacts.is_empty()).collect();
        found.sort_by_key(|(_, pair)| pair.id);
        found.into_iter().map(|(shapes, pair)| (*shapes, &pair.contacts[..])).collect()
    }

    pub fn step(&mut self) {
        let held = self.locked_centers();
        let poses: Vec<Transform> = self.shapes.iter().map(|shape| self.pose_of(shape)).collect();
        let idle = self.find_contacts(&poses);
        let resting = self.wake(idle, &poses);
        let Settings { gravity, step_seconds, .. } = self.settings;
        for (body, resting) in self.bodies.iter_mut().zip(resting) {
            body.sleep.asleep = resting;
            if resting {
                (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
            } else if !body.is_kinematic {
                body.apply_forces(gravity, step_seconds);
            }
        }
        let movers: Vec<Mover> = self.bodies.iter().map(mover).collect();
        let mut constraints = self.constraints(&movers);
        let mut motions: Vec<Motion> =
            self.bodies.iter().map(|body| Motion { velocity: body.velocity, spin: body.spin }).collect();
        let Settings { position_iterations, velocity_iterations, .. } = self.settings;
        for left in (1..=position_iterations).rev() {
            solve_all(&mut constraints, &mut motions, left <= FRICTION_ITERATIONS);
        }
        for task in &mut constraints {
            task.drop_bias();
        }
        let neighbours = self.neighbours();
        for ((body, motion), neighbours) in self.bodies.iter_mut().zip(&motions).zip(neighbours) {
            if body.sleep.asleep || body.is_kinematic {
                continue;
            }
            body.advance(motion.velocity, motion.spin, step_seconds);
            let moving = Moving {
                velocity: motion.velocity,
                spin: motion.spin,
                inverse_mass: body.inverse_mass,
                inverse_inertia: body.inverse_inertia,
                neighbours,
            };
            body.sleep.count_down(&moving, &body.center_to_world, self.settings.sleep_threshold, step_seconds);
        }
        self.project_joints();
        for (body, held) in held {
            let body = &mut self.bodies[body];
            if !body.sleep.asleep && !body.is_kinematic {
                body.keep_locked(held);
            }
        }
        for _ in 0..velocity_iterations {
            solve_all(&mut constraints, &mut motions, true);
        }
        self.forget_who_sleeps();
        self.wake_who_was_left();
        self.pulls.clear();
        for task in constraints {
            match task {
                Task::Contact(keys, constraint, mut patches) => {
                    for (patch, side) in patches.iter_mut().zip(&constraint.sides) {
                        patch.broken = side.broken;
                    }
                    for key in keys {
                        if let Some(pair) = self.pairs.get_mut(&key) {
                            pair.patches.clone_from(&patches);
                        }
                    }
                }
                Task::Joint(rows, joint) => {
                    self.pulls.insert(self.joint_ids[joint], rows.pull().magnitude() / step_seconds);
                }
            }
        }
        for (body, motion) in self.bodies.iter_mut().zip(motions) {
            if !body.sleep.asleep && !body.is_kinematic {
                (body.velocity, body.spin) = (body.locks.moving(motion.velocity), motion.spin);
            }
        }
    }

    fn frames_in_centers(&self, joint: &Joint) -> [Transform; 2] {
        std::array::from_fn(|side| {
            let frame = &joint.frames_in_body[side];
            joint.bodies[side].map_or(*frame, |body| self.bodies[body].center_in_body.within(frame))
        })
    }

    fn project_joints(&mut self) {
        if self.joints.iter().all(|joint| joint.projection_distance.is_none()) {
            return;
        }
        let link = |joint| projection::Link {
            joint,
            sides: self.movable_of(&joint.bodies),
            frames_in_centers: self.frames_in_centers(joint),
        };
        let links: Vec<projection::Link> = self.joints.iter().map(link).collect();
        let mut places: Vec<Transform> = self.bodies.iter().map(|body| body.center_to_world).collect();
        projection::project(&links, &mut places);
        for (body, place) in self.bodies.iter_mut().zip(places) {
            body.center_to_world = place;
        }
    }

    /// Unity writes the place of every awake body with locks after a step, and the engine forgets the contacts of a body
    /// that is moved from outside.
    fn locked_centers(&mut self) -> BTreeMap<BodyId, Vec3> {
        let is_locked = |body: &Body| body.locks != Locks::default();
        let center = |(id, body): (BodyId, &Body)| {
            (id, body.held_center(self.parents.get(&id), self.stored_places.get(&id).copied()))
        };
        let centers = self.bodies.iter().enumerate().filter(|(_, body)| is_locked(body)).map(center).collect();
        let was_placed = |body: BodyId| is_locked(&self.bodies[body]) && !self.bodies[body].sleep.asleep;
        let has_moved = |body: BodyId| !self.bodies[body].is_kinematic && !self.bodies[body].sleep.asleep;
        self.stored_places.retain(|body, _| !has_moved(*body));
        for (key, pair) in &mut self.pairs {
            if [key.0, key.1].into_iter().filter_map(|shape| self.shapes[shape].body).any(was_placed) {
                pair.forget();
            }
        }
        centers
    }

    /// The engine forgets the contacts of a body that was moved from outside.
    pub fn place(&mut self, body: BodyId, pose: &Transform) {
        self.bodies[body].set_pose(pose);
        self.stored_places.remove(&body);
        self.bodies[body].sleep.disturb();
        for (key, pair) in &mut self.pairs {
            if [key.0, key.1].iter().any(|shape| self.shapes[*shape].body == Some(body)) {
                pair.forget();
            }
        }
    }

    fn neighbours(&self) -> Vec<u32> {
        let mut count = vec![0; self.bodies.len()];
        for ((first, second), pair) in &self.pairs {
            let bodies = [first, second].into_iter().filter_map(|shape| self.movable(*shape));
            for body in bodies.filter(|body| pair.uncounted_by != Some(*body)) {
                count[body] += 1;
            }
        }
        for body in self.joints.iter().flat_map(|joint| joint.bodies).flatten() {
            count[body] += 1;
        }
        count
    }

    pub(crate) fn movable(&self, shape: usize) -> Option<BodyId> {
        self.shapes[shape].body.filter(|body| !self.bodies[*body].is_kinematic)
    }

    pub(crate) fn movable_of(&self, bodies: &Bodies) -> Bodies {
        bodies.map(|body| body.filter(|body| !self.bodies[*body].is_kinematic))
    }

    pub(crate) fn pose_of(&self, shape: &Shape) -> Transform {
        shape.body.map_or(shape.place, |body| self.bodies[body].pose().child(&shape.place))
    }

    fn find_contacts(&mut self, poses: &[Transform]) -> Vec<Key> {
        let offset = self.settings.contact_offset;
        let bounds: Vec<Bounds> =
            self.shapes.iter().zip(poses).map(|(shape, pose)| shape.form.bounds(pose, offset)).collect();
        let bodies: Vec<Option<BodyId>> = self.shapes.iter().map(|shape| shape.body).collect();
        let created = std::mem::take(&mut self.new_shapes);
        let Changes { met: near, lost } = self.sweep.update(&bounds, &bodies, &created);
        let early = std::mem::take(&mut self.met_early);
        let (moving, held): (Vec<Key>, Vec<Key>) =
            [early, near].concat().into_iter().partition(|(a, b)| self.movable(*a).or(self.movable(*b)).is_some());
        self.held_pairs.extend(held);
        let uncounted: BTreeMap<Key, BodyId> = std::mem::take(&mut self.uncounted).into_iter().collect();
        for key in self.minded(&moving) {
            self.pairs_made += 1;
            let (id, born, uncounted_by) =
                (self.pair_ids.take(), self.pairs_made, uncounted.get(&(key.0.min(key.1), key.0.max(key.1))).copied());
            self.pairs.insert(key, Pair { id, born, uncounted_by, ..Pair::default() });
        }
        self.leave(&lost);
        let (idle, active): (Vec<_>, Vec<_>) = self.pairs.keys().partition(|key| self.is_idle(key));
        self.touch(&active, poses, true);
        self.free_what_left();
        idle
    }

    fn touch(&mut self, keys: &[Key], poses: &[Transform], is_first_this_step: bool) {
        let reach = self.settings.contact_offset + self.settings.contact_offset;
        let mut met = Vec::new();
        for key in keys {
            let moving = [self.movable(key.0), self.movable(key.1)];
            let forms = [&self.shapes[key.0].form, &self.shapes[key.1].form];
            let Some(pair) = self.pairs.get_mut(key) else { continue };
            let touched = !pair.contacts.is_empty();
            pair.contacts = between(pair, forms, [&poses[key.0], &poses[key.1]], reach);
            match (touched, pair.contacts.is_empty()) {
                (false, false) => met.push((pair.id, *key, moving)),
                (true, true) => self.lose(*key, moving),
                _ => {}
            }
        }
        met.sort_unstable();
        self.regroup(&met, is_first_this_step);
    }

    fn lose(&mut self, key: Key, touched: Bodies) {
        self.lost.push(Hold::Touch(key));
        match touched {
            [Some(a), Some(b)] => self.parted.push([a, b]),
            [Some(body), None] | [None, Some(body)] => self.bodies[body].sleep.disturb(),
            [None, None] => {}
        }
    }

    fn is_idle(&self, key: &Key) -> bool {
        [key.0, key.1].iter().filter_map(|shape| self.shapes[*shape].body).all(|body| {
            let body = &self.bodies[body];
            !body.is_kinematic && body.sleep.asleep && body.sleep.is_due()
        })
    }

    fn wake(&mut self, mut idle: Vec<Key>, poses: &[Transform]) -> Vec<bool> {
        loop {
            let awake: BTreeSet<usize> = (0..self.bodies.len())
                .filter(|body| !self.bodies[*body].sleep.is_due())
                .filter_map(|body| self.groups.of(body))
                .collect();
            let rests = |body: BodyId| self.groups.of(body).is_none_or(|group| !awake.contains(&group));
            let resting: Vec<bool> = (0..self.bodies.len()).map(rests).collect();
            let wakes = |shape: usize| self.movable(shape).is_some_and(|body| !resting[body]);
            let (woken, still): (Vec<_>, Vec<_>) = idle.into_iter().partition(|key| wakes(key.0) || wakes(key.1));
            if woken.is_empty() {
                return resting;
            }
            self.touch(&woken, poses, false);
            idle = still;
        }
    }

    fn forget_who_sleeps(&mut self) {
        let idle: Vec<Key> = self.pairs.keys().filter(|key| self.is_idle(key)).copied().collect();
        for key in idle {
            if let Some(pair) = self.pairs.get_mut(&key) {
                pair.forget();
            }
        }
    }

    /// When two bodies part and only one of them falls asleep in that step, the engine wakes both for the next.
    fn wake_who_was_left(&mut self) {
        for bodies in std::mem::take(&mut self.parted) {
            let [is_asleep, other_is_asleep] = bodies.map(|body| self.bodies[body].sleep.asleep);
            if is_asleep != other_is_asleep {
                for body in bodies {
                    self.bodies[body].sleep.disturb();
                }
            }
        }
    }

    fn minded(&self, near: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let kept_apart: BTreeSet<[usize; 2]> = self
            .joints
            .iter()
            .filter(|joint| !joint.bodies_collide)
            .filter_map(|joint| if let [Some(a), Some(b)] = joint.bodies { Some([a.min(b), a.max(b)]) } else { None })
            .collect();
        let minded = |(first, second): &&(usize, usize)| {
            let (one, other) = (&self.shapes[*first], &self.shapes[*second]);
            let is_joined = |a: usize, b: usize| kept_apart.contains(&[a.min(b), a.max(b)]);
            let joined = one.body.zip(other.body).is_some_and(|(a, b)| is_joined(a, b));
            !joined && self.layers_met[one.layer as usize % 32] >> (other.layer % 32) & 1 == 1
        };
        near.iter().filter(minded).map(|key| self.moving_first(*key)).collect()
    }

    fn moving_first(&self, (first, second): (usize, usize)) -> (usize, usize) {
        if self.shapes[first].body.is_none() { (second, first) } else { (first, second) }
    }

    fn leave(&mut self, lost: &[Key]) {
        self.held_pairs.retain(|key| !lost.contains(key));
        for key in lost {
            let key = self.moving_first(*key);
            let Some(pair) = self.pairs.remove(&key) else { continue };
            self.pair_ids.give_back(pair.id);
            if !pair.contacts.is_empty() {
                self.lose(key, [self.movable(key.0), self.movable(key.1)]);
            }
        }
    }

    fn link(&self, hold: Hold, bodies: Bodies, owners: Bodies) -> Link {
        let is_to_a_held_body = owners.iter().flatten().any(|body| self.bodies[*body].is_kinematic);
        Link { hold, bodies, is_to_a_held_body }
    }

    fn regroup(&mut self, met: &[(usize, Key, Bodies)], is_first_this_step: bool) {
        let (new_links, lost) = (std::mem::take(&mut self.new_links), std::mem::take(&mut self.lost));
        let joined = new_links.iter().map(|(id, bodies)| self.link(Hold::Joint(*id), self.movable_of(bodies), *bodies));
        let touching = met.iter().map(|(_, key, bodies)| {
            let mut older_first = *bodies;
            older_first.sort_unstable();
            self.link(Hold::Touch(*key), older_first, [self.shapes[key.0].body, self.shapes[key.1].body])
        });
        let has_gone = |link: &Link| matches!(link.hold, Hold::Joint(_)) && lost.contains(&link.hold);
        let (passing, links): (Vec<Link>, Vec<Link>) = joined.chain(touching).partition(has_gone);
        let mut changed = self.groups.drop_links(&lost);
        changed.extend(passing.iter().flat_map(|link| link.bodies).flatten());
        self.groups.remove_bodies(&self.leaving_bodies);
        self.groups.connect(&links);
        if is_first_this_step {
            changed.extend(self.groups.lean_on_held_bodies());
        }
        self.groups.build_again_around(&changed);
        for (turn, key) in self.groups.touches() {
            if let Some(pair) = self.pairs.get_mut(&key) {
                pair.turn = turn;
            }
        }
    }

    fn constraints(&mut self, movers: &[Mover]) -> Vec<Task> {
        const AFTER_ALL: (Reverse<usize>, usize) = (Reverse(0), usize::MAX);
        let Settings { step_seconds, bounce_threshold, .. } = self.settings;
        let rates = Rates { per_second: 1.0 / step_seconds, bounce_threshold: -bounce_threshold };
        let ground = Mover {
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            inverse_mass: 0.0,
            inverse_inertia: UNMOVED,
            center: Transform::IDENTITY,
        };
        let held: Vec<Bodies> = self.joints.iter().map(|joint| self.movable_of(&joint.bodies)).collect();
        let frames: Vec<[Transform; 2]> = self.joints.iter().map(|joint| self.frames_in_centers(joint)).collect();
        let mut found = Vec::new();
        for (key, pair) in &mut self.pairs {
            if pair.contacts.is_empty() {
                pair.patches.clear();
                continue;
            }
            let shapes = [&self.shapes[key.0], &self.shapes[key.1]];
            let bodies = shapes.map(|shape| shape.body.filter(|body| !self.bodies[*body].is_kinematic));
            if bodies.iter().flatten().all(|body| self.bodies[*body].sleep.asleep) {
                continue;
            }
            let sides = shapes.map(|shape| shape.body.map_or(&ground, |body| &movers[body]));
            let surfaces = shapes.map(|shape| shape.surface);
            found.push(Touching {
                turn: pair.turn,
                keys: vec![*key],
                owners: shapes.map(|shape| shape.body),
                bodies,
                sides,
                points: pair.contacts.iter().map(|contact| Point { contact: *contact, surfaces }).collect(),
                patches: &pair.patches,
            });
        }

        let turns = self.groups.turns();
        let turn = |touching: &Touching| match touching.owners {
            [Some(a), Some(b)] => {
                let held_last = |body: BodyId| if self.bodies[body].is_kinematic { AFTER_ALL } else { turns[body] };
                (false, held_last(a.max(b)), held_last(a.min(b)).1)
            }
            [Some(body), None] | [None, Some(body)] => (true, turns[body], usize::MAX),
            [None, None] => (true, AFTER_ALL, usize::MAX),
        };
        found.sort_by_cached_key(|touching| (turn(touching), touching.turn));
        let found = one_for_each_pair_of_bodies(found);
        let asleep = |joint: usize| held[joint].iter().flatten().all(|body| self.bodies[*body].sleep.asleep);
        let joints: Vec<usize> = (0..self.joints.len()).rev().filter(|joint| !asleep(*joint)).collect();
        let group_of = |bodies: &Bodies| bodies.iter().flatten().next().and_then(|body| self.groups.of(*body));
        let constrained = joints.iter().map(|joint| &held[*joint]).chain(found.iter().map(|touching| &touching.bodies));
        let constrained: BTreeSet<usize> = constrained.filter_map(group_of).collect();
        let is_awake = |body: &usize| !self.bodies[*body].sleep.asleep;
        let awake: BTreeSet<usize> =
            (0..self.bodies.len()).filter(is_awake).filter_map(|body| self.groups.of(body)).collect();
        let packs = self.groups.packed(&awake.into_iter().collect::<Vec<_>>(), &constrained);
        let mut ordered = Vec::with_capacity(joints.len() + found.len());
        for groups in packs {
            let is_here = |bodies: &Bodies| group_of(bodies).is_some_and(|group| groups.contains(&group));
            let joints: Vec<usize> = joints.iter().copied().filter(|joint| is_here(&held[*joint])).collect();
            let found: Vec<&Touching> = found.iter().filter(|touching| is_here(&touching.bodies)).collect();
            let bodies: Vec<Bodies> =
                joints.iter().map(|joint| held[*joint]).chain(found.iter().map(|contact| contact.bodies)).collect();
            for round in in_rounds(&bodies, joints.len(), self.bodies.len()) {
                for alike in round.chunk_by(|one, other| (*one < joints.len()) == (*other < joints.len())) {
                    for batch in alike.chunks(BATCH) {
                        if batch[0] < joints.len() {
                            let rows = batch.iter().map(|index| {
                                let own = joints[*index];
                                let (bodies, joint) = (held[own], &self.joints[own]);
                                let sides = joint.bodies.map(|body| body.map_or(&ground, |body| &movers[body]));
                                (own, joint.rows(bodies, sides, &frames[own], step_seconds))
                            });
                            let rows: Vec<_> = rows.collect();
                            // The engine calculates four at once only when all of them have something to solve.
                            let is_batched = batch.len() == BATCH && rows.iter().all(|(_, rows)| !rows.are_none());
                            let tasks = rows.into_iter().map(|(own, rows)| Task::Joint(rows.batched(is_batched), own));
                            ordered.extend(tasks);
                        } else {
                            let touching: Vec<&Touching> =
                                batch.iter().map(|index| found[*index - joints.len()]).collect();
                            ordered.extend(in_a_batch(&touching, &rates));
                        }
                    }
                }
            }
        }
        ordered
    }
}

impl Pair {
    fn forget(&mut self) {
        (self.manifold, self.patches) = (Manifold::default(), vec![]);
    }
}

fn one_for_each_pair_of_bodies(sorted: Vec<Touching>) -> Vec<Touching> {
    let mut whole: Vec<Touching> = Vec::with_capacity(sorted.len());
    for touching in sorted {
        let fits = |last: &&mut Touching| {
            last.owners == touching.owners && last.points.len() + touching.points.len() <= MOST_IN_ONE
        };
        if let Some(last) = whole.last_mut().filter(fits) {
            last.keys.extend(touching.keys);
            last.points.extend(touching.points);
        } else {
            whole.push(touching);
        }
    }
    for touching in whole.iter_mut().filter(|touching| touching.keys.len() > 1) {
        touching.points = merged(&touching.points);
    }
    whole
}

fn in_a_batch(batch: &[&Touching], rates: &Rates) -> Vec<Task> {
    let four = batch.len() == BATCH;
    let held: Vec<Vec<Held>> = batch
        .iter()
        .map(|Touching { patches, points, sides: [a, b], .. }| {
            friction::held(patches, points, [&a.center, &b.center], four)
        })
        .collect();
    let most_sides = held.iter().map(Vec::len).max().unwrap_or_default();
    let most = |side: usize| held.iter().filter_map(|held| held.get(side)).map(|held| held.points.len()).max();
    let most_points: Vec<usize> = (0..most_sides).filter_map(most).collect();
    let how = if four { Arithmetic::FourAtOnce { most_points: &most_points } } else { Arithmetic::Alone };
    let task = |(touching, held): (&&Touching, &Vec<Held>)| {
        let constraint = Constraint::new(touching.bodies, touching.sides, held, rates, how);
        Task::Contact(touching.keys.clone(), constraint, held.iter().map(|held| held.patch.clone()).collect())
    };
    batch.iter().zip(&held).map(task).collect()
}

fn between(pair: &mut Pair, [a, b]: [&Form; 2], [place_a, place_b]: [&Transform; 2], reach: f32) -> Vec<Contact> {
    if a.rank() > b.rank() {
        let found = between(pair, [b, a], [place_b, place_a], reach);
        return found.into_iter().map(|contact| Contact { normal: -contact.normal, ..contact }).collect();
    }
    let places = [place_a, place_b];
    match (a, b) {
        (Form::Box { half: half_a }, Form::Box { half: half_b }) => {
            boxes::contacts(&mut pair.manifold, [*half_a, *half_b], places, reach, LENGTH_SCALE)
        }
        (Form::Sphere { radius }, Form::Box { half }) => {
            round::sphere_and_box(place_a.position, *radius, place_b, *half, reach).into_iter().collect()
        }
        (Form::Sphere { radius: a }, Form::Sphere { radius: b }) => {
            round::two_spheres([place_a.position, place_b.position], [*a, *b], reach).into_iter().collect()
        }
        (Form::Sphere { radius }, Form::Capsule(capsule)) => {
            capsule::sphere_and_capsule(place_a.position, *radius, *capsule, place_b, reach).into_iter().collect()
        }
        (Form::Sphere { radius }, Form::Hull(solid)) => {
            capsule::sphere_and_hull(&mut pair.manifold, *radius, solid, places, reach, LENGTH_SCALE)
                .into_iter()
                .collect()
        }
        (Form::Capsule(a), Form::Capsule(b)) => capsule::two_capsules([*a, *b], places, reach),
        (Form::Capsule(capsule), Form::Box { half }) => {
            capsule::capsule_and_box(&mut pair.manifold, *capsule, *half, places, reach, LENGTH_SCALE)
        }
        (Form::Capsule(capsule), Form::Hull(solid)) => {
            capsule::capsule_and_hull(&mut pair.manifold, *capsule, solid, places, reach, LENGTH_SCALE)
        }
        (Form::Box { half }, Form::Hull(solid)) => {
            solids::box_and_hull(&mut pair.manifold, *half, solid, places, reach, LENGTH_SCALE)
        }
        (Form::Hull(a), Form::Hull(b)) => solids::two_hulls(&mut pair.manifold, [a, b], places, reach, LENGTH_SCALE),
        _ => unreachable!("sorted by rank"),
    }
}

fn mover(body: &Body) -> Mover {
    Mover {
        velocity: body.velocity,
        spin: body.spin,
        inverse_mass: if body.is_kinematic { 0.0 } else { body.inverse_mass },
        inverse_inertia: if body.is_kinematic { UNMOVED } else { body.world_inverse_inertia() },
        center: body.center_to_world,
    }
}

fn solve_all(tasks: &mut [Task], motions: &mut [Motion], with_friction: bool) {
    for task in tasks {
        let [a, b] = task.bodies();
        let mut motion_a = a.map_or(Motion::default(), |a| motions[a]);
        let mut motion_b = b.map_or(Motion::default(), |b| motions[b]);
        task.solve(&mut motion_a, &mut motion_b, with_friction);
        for (body, motion) in [(a, motion_a), (b, motion_b)] {
            if let Some(body) = body {
                motions[body] = motion;
            }
        }
    }
}
