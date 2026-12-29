use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::body::{Body, Locks, UNIT};
use crate::bounds::{self, Bounds};
use crate::capsule::Capsule;
use crate::constraint::{Arithmetic, Constraint, Motion, Mover, Rates};
use crate::contacts;
use crate::friction::{self, Held, Patch, Surface};
use crate::groups::{Groups, Hold, Ids, Link};
use crate::holding::Early;
use crate::hull::Solid;
use crate::joint::Joint;
use crate::lasting::Lasting;
use crate::lists::Lists;
use crate::manifold::{Contact, Manifold};
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::merge::{Point, merged};
use crate::population::{JointId, ShapeId};
use crate::projection;
use crate::queries::Queries;
use crate::query_tree::Span;
use crate::rounds::{Bodies, in_rounds};
use crate::rows::Rows;
use crate::sleep::Moving;
use crate::smoothing::Smoothing;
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
    pub shapes_elsewhere: usize,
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
            shapes_elsewhere: 0,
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
    pub(crate) fn rank(&self) -> u8 {
        match self {
            Self::Sphere { .. } => 0,
            Self::Capsule(_) => 1,
            Self::Box { .. } => 2,
            Self::Hull(_) => 3,
        }
    }

    fn middle_and_reach(&self, place: &Transform) -> (Vec3, Vec3) {
        match self {
            Self::Sphere { radius } => (place.position, vec3(*radius, *radius, *radius)),
            Self::Capsule(capsule) => (place.position, bounds::reach_of_capsule(place, *capsule)),
            Self::Box { half } => (place.position, bounds::reach_of_box(place, *half)),
            Self::Hull(solid) => bounds::around_hull(place, solid),
        }
    }

    pub(crate) fn middle_and_half(&self, place: &Transform) -> (Vec3, Vec3) {
        let (center, reach) = self.middle_and_reach(place);
        bounds::middle_and_half(center, reach)
    }

    pub(crate) fn span(&self, place: &Transform) -> Span {
        let (middle, reach) = self.middle_and_reach(place);
        Span { low: middle - reach, high: middle + reach }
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
    pub(crate) id: Option<usize>,
    pub(crate) id_until_now: Option<usize>,
    pub(crate) born: u64,
    manifold: Manifold,
    turn: usize,
    patches: Vec<Patch>,
    pub(crate) contacts: Vec<Contact>,
    pub(crate) has_just_met: bool,
    pub(crate) has_met_before: bool,
}

#[derive(Clone, Debug)]
pub struct Touched {
    pub shapes: (usize, usize),
    pub contacts: Vec<Contact>,
    pub is_new: bool,
}

#[derive(Clone)]
pub struct Scene {
    pub settings: Settings,
    pub layers_met: [u32; 32],
    pub bodies: Vec<Body>,
    pub parents: BTreeMap<BodyId, Object>,
    pub hangs_from: BTreeMap<BodyId, BodyId>,
    pub stored_places: BTreeMap<BodyId, Local>,
    pub(crate) smoothing: Smoothing,
    pub(crate) targets: BTreeMap<BodyId, Transform>,
    pub(crate) settling: BTreeMap<BodyId, u8>,
    pub(crate) bodies_elsewhere: usize,
    pub(crate) are_held_elsewhere: bool,
    pub shapes: Vec<Shape>,
    pub joints: Vec<Joint>,
    pub(crate) joint_ids: Vec<JointId>,
    pub(crate) joints_made: usize,
    pub(crate) pulls: BTreeMap<JointId, f32>,
    pub(crate) pairs: BTreeMap<(usize, usize), Pair>,
    pub(crate) touched: Vec<Touched>,
    pub(crate) lasting: Lasting,
    pub(crate) pair_ids: Ids,
    pub(crate) body_ids: Ids,
    pub(crate) numbers: Ids,
    pub(crate) body_numbers: BTreeMap<BodyId, usize>,
    pub(crate) fixed_numbers: BTreeMap<usize, usize>,
    pub(crate) leaving_numbers: Vec<usize>,
    pub(crate) shape_ids: Ids,
    pub(crate) sweep: Sweep,
    pub(crate) groups: Groups,
    pub(crate) new_links: Vec<(JointId, Bodies)>,
    pub(crate) lists: Lists,
    pub(crate) filtered_first: BTreeMap<Key, usize>,
    pub(crate) filtered_bodies: Vec<BodyId>,
    pub(crate) new_shapes: Vec<ShapeId>,
    pub(crate) gone_bodies: BTreeSet<BodyId>,
    pub(crate) gone_shapes: BTreeSet<ShapeId>,
    pub(crate) leaving_bodies: Vec<BodyId>,
    pub(crate) leaving_shapes: Vec<ShapeId>,
    pub(crate) lost: Vec<Hold>,
    parted: Vec<[BodyId; 2]>,
    pub(crate) met_early: Vec<Early>,
    pairs_made: u64,
    pub(crate) queries: Queries,
}

pub(crate) type Key = (ShapeId, ShapeId);

struct Touching<'a> {
    turn: usize,
    keys: Vec<Key>,
    owners: Bodies,
    bodies: Bodies,
    sides: [&'a Mover; 2],
    points: Vec<Point>,
    patches: &'a [Patch],
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    Free((Reverse<(bool, usize)>, usize)),
    Held(Reverse<usize>),
    Ground,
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

/// Measured before the first map: the start of the game has given back this many, and the engine takes the last one first.
const NUMBERS_GIVEN_BACK: usize = 1418;
const BATCH: usize = 4;
const MOST_IN_ONE: usize = 64;
const UNMOVED: Mat33 = Mat33 { columns: [Vec3::ZERO; 3] };
const FRICTION_ITERATIONS: u8 = 3;

impl Scene {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            layers_met: [u32::MAX; 32],
            bodies: vec![],
            parents: BTreeMap::new(),
            hangs_from: BTreeMap::new(),
            stored_places: BTreeMap::new(),
            smoothing: Smoothing::default(),
            targets: BTreeMap::new(),
            settling: BTreeMap::new(),
            bodies_elsewhere: 0,
            are_held_elsewhere: false,
            shapes: vec![],
            joints: vec![],
            joint_ids: vec![],
            joints_made: 0,
            pulls: BTreeMap::new(),
            pairs: BTreeMap::new(),
            touched: vec![],
            lasting: Lasting::default(),
            pair_ids: Ids::default(),
            body_ids: Ids::default(),
            numbers: Ids::all_given_back(NUMBERS_GIVEN_BACK),
            body_numbers: BTreeMap::new(),
            fixed_numbers: BTreeMap::new(),
            leaving_numbers: vec![],
            shape_ids: Ids::default(),
            sweep: Sweep::default(),
            groups: Groups::default(),
            new_links: vec![],
            lists: Lists::default(),
            filtered_first: BTreeMap::new(),
            filtered_bodies: vec![],
            new_shapes: vec![],
            gone_bodies: BTreeSet::new(),
            gone_shapes: BTreeSet::new(),
            leaving_bodies: vec![],
            leaving_shapes: vec![],
            lost: vec![],
            parted: vec![],
            met_early: vec![],
            pairs_made: 0,
            queries: Queries::default(),
        }
    }

    pub fn touches(&self) -> &[Touched] {
        &self.touched
    }

    pub fn step(&mut self) {
        self.note_where_everyone_was();
        let hanging = self.hanging();
        let held = self.locked_centers();
        let mut poses = self.poses();
        let misplaced = self.places_from_the_center_before();
        self.new_shapes.sort_unstable();
        let created = std::mem::take(&mut self.new_shapes);
        let early = std::mem::take(&mut self.met_early);
        self.find_pairs(&poses, &created, early);
        for (shape, place) in misplaced {
            poses[shape] = place;
        }
        let rested = self.resting();
        let is_in_a_sleeping_group = |body: &usize| self.bodies[*body].sleep.asleep && rested[*body];
        let sleepers: Vec<usize> = (0..self.bodies.len()).filter(is_in_a_sleeping_group).collect();
        let idle = self.find_contacts(&poses);
        let resting = self.wake(idle, &poses);
        self.groups.note_who_woke(sleepers.into_iter().filter(|body| !resting[*body]));
        let Settings { gravity, step_seconds, .. } = self.settings;
        self.give_back_ids_of_sleepers(&resting);
        let slept: Vec<bool> = self.bodies.iter().map(|body| body.sleep.asleep).collect();
        for (body, resting) in self.bodies.iter_mut().zip(resting) {
            body.sleep.asleep = resting;
            if resting {
                (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
            } else if !body.is_kinematic {
                body.apply_forces(gravity, step_seconds);
            }
        }
        self.speed_up_the_led();
        self.list_who_woke_or_fell_asleep(&slept);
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
        self.reach_the_targets();
        self.index_after_a_step();
        self.note_touches();
        self.find_pairs_after_the_step();
        for (id, held) in held {
            let body = &mut self.bodies[id];
            if !body.sleep.asleep && !body.is_kinematic {
                body.keep_locked(held);
                self.body_was_placed(id);
            }
        }
        self.follow_what_they_hang_from(hanging);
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

    fn hanging(&self) -> Vec<(BodyId, BodyId, Local)> {
        let place = |body: &BodyId| {
            let stored = self.stored_places.get(body).copied();
            stored.unwrap_or_else(|| self.parents[body].local(&self.bodies[*body].pose(), UNIT))
        };
        self.hangs_from.iter().map(|(body, above)| (*body, *above, place(body))).collect()
    }

    /// Unity moves the objects from the top down after a step. What hangs below a body is carried along, and its locked
    /// part stays where that brings it.
    fn follow_what_they_hang_from(&mut self, hanging: Vec<(BodyId, BodyId, Local)>) {
        for (body, above, local) in hanging {
            let moved = self.parents[&body].moved_to(&self.bodies[above].pose());
            let own = &mut self.bodies[body];
            if own.locks != Locks::default() && !own.sleep.asleep && !own.is_kinematic {
                own.keep_locked(moved.holding(local).place().point(own.center_in_body.position));
            }
            self.parents.insert(body, moved);
        }
    }

    /// The engine forgets the contacts of a body that was moved from outside.
    pub fn place(&mut self, body: BodyId, pose: &Transform) {
        self.bodies[body].set_pose(pose);
        self.bodies[body].center_before = None;
        self.stored_places.remove(&body);
        self.start_smoothing_over(body);
        self.body_was_placed(body);
        self.bodies[body].sleep.disturb();
        for (key, pair) in &mut self.pairs {
            if [key.0, key.1].iter().any(|shape| self.shapes[*shape].body == Some(body)) {
                pair.forget();
            }
        }
    }

    fn neighbours(&self) -> Vec<u32> {
        let mut count = vec![0; self.bodies.len()];
        for (first, second) in self.pairs.keys() {
            let bodies = [first, second].into_iter().filter_map(|shape| self.movable(*shape));
            for body in bodies {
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

    fn poses(&self) -> Vec<Transform> {
        self.shapes.iter().map(|shape| self.pose_of(shape)).collect()
    }

    /// The engine sweeps again after every step, for its continuous collisions, and Unity puts the bodies with locks
    /// back in place only after that. A pair that meets in one place and not in the other starts anew in every step.
    fn find_pairs_after_the_step(&mut self) {
        let poses = self.poses();
        self.find_pairs(&poses, &[], vec![]);
    }

    fn find_pairs(&mut self, poses: &[Transform], created: &[usize], mut early: Vec<Early>) {
        let offset = self.settings.contact_offset;
        let bounds: Vec<Bounds> =
            self.shapes.iter().zip(poses).map(|(shape, pose)| shape.form.bounds(pose, offset)).collect();
        let bodies: Vec<Option<BodyId>> = self.shapes.iter().map(|shape| shape.body).collect();
        let Changes { met: near, lost } = self.sweep.update(&bounds, &bodies, created);
        let filtered_first = std::mem::take(&mut self.filtered_first);
        early.sort_by_key(|early| filtered_first.get(&early.key).copied().unwrap_or(usize::MAX));
        let near: Vec<Early> = early.into_iter().chain(near.into_iter().map(Early::new)).collect();
        let keys: Vec<Key> = near.iter().map(|early| early.key).collect();
        let minded: BTreeSet<Key> = self.minded(&keys).into_iter().collect();
        let mut listed = Vec::new();
        for Early { key, id, has_met_before } in near {
            self.pairs_made += 1;
            let born = self.pairs_made;
            let is_moving = self.movable(key.0).or(self.movable(key.1)).is_some();
            let key = self.moving_first(key);
            if is_moving && minded.contains(&key) {
                let id = Some(id.unwrap_or_else(|| self.pair_ids.take()));
                let pair = Pair { id, born, has_met_before, ..Pair::default() };
                self.pairs.insert(key, pair);
                listed.push(key);
                continue;
            }
            if has_met_before {
                self.lose(key);
            }
            if is_moving {
                self.unlist(key);
            } else {
                listed.push(key);
            }
            if let Some(id) = id {
                self.pair_ids.give_back(id);
            }
        }
        self.list(&listed);
        self.leave(&lost);
    }

    /// When a body is weighed again, the engine moves its center first and places the shapes that have a pair with it
    /// before it knows where the center now is in the body. They stay there for the contacts of the next step.
    fn places_from_the_center_before(&mut self) -> Vec<(usize, Transform)> {
        let filtered_anew = std::mem::take(&mut self.filtered_bodies);
        let is_filtered_anew =
            |shape: &usize| self.shapes[*shape].body.is_some_and(|body| filtered_anew.contains(&body));
        let active = self.pairs.keys().filter(|key| !self.is_idle(key)).flat_map(|key| [key.0, key.1]);
        let paired: BTreeSet<usize> = active.chain((0..self.shapes.len()).filter(is_filtered_anew)).collect();
        let place = |shape: usize| {
            let own = &self.shapes[shape];
            let body = &self.bodies[own.body?];
            let there = body.center_to_world.child(&body.center_before?.inverse()).child(&own.place);
            Some((shape, there))
        };
        let misplaced = paired.into_iter().filter_map(place).collect();
        self.bodies.iter_mut().for_each(|body| body.center_before = None);
        misplaced
    }

    fn find_contacts(&mut self, poses: &[Transform]) -> Vec<Key> {
        let (idle, active): (Vec<_>, Vec<_>) = self.pairs.keys().partition(|key| self.is_idle(key));
        for key in &idle {
            if let Some(pair) = self.pairs.get_mut(key) {
                pair.has_just_met = false;
            }
        }
        self.touch(&active, poses, true);
        self.free_what_left();
        idle
    }

    fn touch(&mut self, keys: &[Key], poses: &[Transform], is_first_this_step: bool) {
        let reach = self.settings.contact_offset + self.settings.contact_offset;
        let mut met = Vec::new();
        self.number(keys);
        for key in keys {
            let forms = [&self.shapes[key.0].form, &self.shapes[key.1].form];
            let Some(pair) = self.pairs.get_mut(key) else { continue };
            let touched = !pair.contacts.is_empty() || std::mem::take(&mut pair.has_met_before);
            pair.contacts = contacts::between(&mut pair.manifold, forms, [&poses[key.0], &poses[key.1]], reach);
            pair.has_just_met = !touched;
            match (touched, pair.contacts.is_empty()) {
                (false, false) => met.push((pair.id, *key)),
                (true, true) => self.lose(*key),
                _ => {}
            }
        }
        met.sort_unstable();
        self.regroup(&met, is_first_this_step);
    }

    fn number(&mut self, keys: &[Key]) {
        let mut nameless: Vec<Key> = keys.iter().filter(|key| self.pairs[key].id.is_none()).copied().collect();
        nameless.sort_by_key(|key| self.pairs[key].born);
        for key in nameless {
            let id = Some(self.pair_ids.take());
            if let Some(pair) = self.pairs.get_mut(&key) {
                pair.id = id;
            }
        }
    }

    /// The engine looks at no pair whose bodies sleep, and another pair can have its number.
    fn give_back_ids_of_sleepers(&mut self, resting: &[bool]) {
        let places: BTreeMap<BodyId, usize> = self.groups.members_from_the_last().zip(0..).collect();
        let mut tired: Vec<(usize, u64, Key)> = Vec::new();
        for (key, pair) in self.pairs.iter().filter(|(_, pair)| pair.id.is_some()) {
            let bodies = [key.0, key.1].into_iter().filter_map(|shape| self.movable(shape));
            if bodies.clone().all(|body| resting[body]) {
                tired.push((bodies.map(|body| places[&body]).max().unwrap_or_default(), pair.born, *key));
            }
        }
        tired.sort_unstable();
        for (.., key) in tired {
            let Some(pair) = self.pairs.get_mut(&key) else { continue };
            pair.id_until_now = pair.id.take();
            if let Some(id) = pair.id_until_now {
                self.pair_ids.give_back(id);
            }
        }
    }

    fn lose(&mut self, key: Key) {
        self.lost.push(Hold::Touch(key));
        match [key.0, key.1].map(|shape| self.shapes[shape].body) {
            [Some(a), Some(b)] => self.parted.push([a, b]),
            [Some(body), None] | [None, Some(body)] => self.bodies[body].sleep.disturb(),
            [None, None] => {}
        }
    }

    fn is_idle(&self, key: &Key) -> bool {
        [key.0, key.1].iter().filter_map(|shape| self.shapes[*shape].body).all(|body| {
            let body = &self.bodies[body];
            body.is_kinematic || body.sleep.asleep && body.sleep.is_due()
        })
    }

    fn resting(&self) -> Vec<bool> {
        let awake: BTreeSet<usize> = (0..self.bodies.len())
            .filter(|body| !self.bodies[*body].is_kinematic && !self.bodies[*body].sleep.is_due())
            .filter_map(|body| self.groups.of(body))
            .collect();
        let rests = |body: BodyId| self.groups.of(body).is_none_or(|group| !awake.contains(&group));
        (0..self.bodies.len()).map(rests).collect()
    }

    fn wake(&mut self, mut idle: Vec<Key>, poses: &[Transform]) -> Vec<bool> {
        loop {
            let resting = self.resting();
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

    pub(crate) fn minded(&self, near: &[(usize, usize)]) -> Vec<(usize, usize)> {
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

    pub(crate) fn moving_first(&self, (first, second): (usize, usize)) -> (usize, usize) {
        match [first, second].map(|shape| self.shapes[shape].body) {
            [None, Some(_)] => (second, first),
            [Some(one), Some(other)] if self.body_numbers[&one] < self.body_numbers[&other] => (second, first),
            _ => (first, second),
        }
    }

    fn leave(&mut self, lost: &[Key]) {
        for key in lost {
            let key = self.moving_first(*key);
            self.unlist(key);
            let Some(pair) = self.pairs.remove(&key) else { continue };
            if let Some(id) = pair.id {
                self.pair_ids.give_back(id);
            }
            if !pair.contacts.is_empty() || pair.has_met_before {
                self.lose(key);
            }
        }
    }

    fn link(&self, hold: Hold, bodies: Bodies) -> Link {
        Link { hold, bodies, are_held: bodies.map(|body| body.is_some_and(|body| self.bodies[body].is_kinematic)) }
    }

    fn held_bodies(&self) -> usize {
        let is_held = |body: &BodyId| self.is_here(*body) && self.bodies[*body].is_kinematic;
        let elsewhere = if self.are_held_elsewhere { self.bodies_elsewhere } else { 0 };
        elsewhere + (0..self.bodies.len()).filter(is_held).count()
    }

    fn regroup(&mut self, met: &[(Option<usize>, Key)], is_first_this_step: bool) {
        let (new_links, lost) = (std::mem::take(&mut self.new_links), std::mem::take(&mut self.lost));
        let joined = new_links.iter().map(|(id, bodies)| self.link(Hold::Joint(*id), *bodies));
        let touching = met
            .iter()
            .map(|(_, key)| self.link(Hold::Touch(*key), [key.0, key.1].map(|shape| self.shapes[shape].body)));
        let has_gone = |link: &Link| matches!(link.hold, Hold::Joint(_)) && lost.contains(&link.hold);
        let (passing, links): (Vec<Link>, Vec<Link>) = joined.chain(touching).partition(has_gone);
        self.groups.meet_at_the_held();
        self.groups.make_room(self.held_bodies(), &links);
        let mut changed = self.groups.drop_links(&lost);
        changed.extend(passing.iter().flat_map(|link| link.bodies).flatten());
        self.groups.remove_bodies(&self.leaving_bodies);
        self.groups.connect(&links);
        if is_first_this_step {
            let is_led = |body: usize| self.targets.contains_key(&body) || self.settling.contains_key(&body);
            changed.extend(self.groups.lean_on_held_bodies(|body| !self.bodies[body].sleep.asleep || is_led(body)));
        }
        self.groups.build_again_around(&changed);
        for (turn, key) in self.groups.touches() {
            if let Some(pair) = self.pairs.get_mut(&key) {
                pair.turn = turn;
            }
        }
    }

    fn constraints(&mut self, movers: &[Mover]) -> Vec<Task> {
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

        let (turns, held_turns) = (self.groups.turns(), self.groups.turns_of_held_bodies());
        let turn = |body: Option<BodyId>, key: &Key| match body {
            Some(body) if self.bodies[body].is_kinematic => {
                Turn::Held(Reverse(held_turns.get(key).copied().unwrap_or_default()))
            }
            Some(body) => Turn::Free(turns[body]),
            None => Turn::Ground,
        };
        found.sort_by_cached_key(|touching| {
            let ([first, second], key) = (touching.owners, &touching.keys[0]);
            (turn(second, key), turn(first, key), touching.turn)
        });
        let found = one_for_each_pair_of_bodies(found);
        let asleep = |joint: usize| held[joint].iter().flatten().all(|body| self.bodies[*body].sleep.asleep);
        let joints: Vec<usize> = (0..self.joints.len()).rev().filter(|joint| !asleep(*joint)).collect();
        let group_of = |bodies: &Bodies| bodies.iter().flatten().next().and_then(|body| self.groups.of(*body));
        let constrained = joints.iter().map(|joint| &held[*joint]).chain(found.iter().map(|touching| &touching.bodies));
        let constrained: BTreeSet<usize> = constrained.filter_map(group_of).collect();
        let is_awake = |body: &usize| !self.bodies[*body].sleep.asleep;
        let awake: BTreeSet<usize> =
            (0..self.bodies.len()).filter(is_awake).filter_map(|body| self.groups.of(body)).collect();
        let packs = self.groups.packed(&awake, &constrained);
        let mut ordered = Vec::with_capacity(joints.len() + found.len());
        for groups in packs {
            let is_here = |bodies: &Bodies| group_of(bodies).is_some_and(|group| groups.contains(&group));
            let joints: Vec<usize> = joints.iter().copied().filter(|joint| is_here(&held[*joint])).collect();
            let found: Vec<&Touching> = found.iter().filter(|touching| is_here(&touching.bodies)).collect();
            let bodies: Vec<Bodies> =
                joints.iter().map(|joint| held[*joint]).chain(found.iter().map(|contact| contact.bodies)).collect();
            for round in in_rounds(&bodies, self.bodies.len()) {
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
    pub(crate) fn forget(&mut self) {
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
