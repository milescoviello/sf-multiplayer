use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::body::{Body, Locks, UNIT};
use crate::bounds::{self, Bounds};
use crate::capsule::Capsule;
use crate::constraint::{Motion, Mover};
use crate::constraints::{Workspace, mover};
use crate::contacts;
use crate::friction::{Patch, Surface};
use crate::groups::{Groups, Hold, Ids, Link};
use crate::holding::Early;
use crate::hull::Solid;
use crate::joint::Joint;
use crate::lasting::Lasting;
use crate::lists::{Lists, Owner, sorted};
use crate::manifold::{Contact, Manifold};
use crate::mass::Balance;
use crate::math::{Transform, Vec3, vec3};
use crate::population::{JointId, ShapeId};
use crate::projection::{Chains, Hinge};
use crate::queries::Queries;
use crate::query_tree::Span;
use crate::reach::Reach;
use crate::rounds::Bodies;
use crate::sleep::Moving;
use crate::smoothing::Smoothing;
use crate::solver::Touch;
use crate::sweep::{Changes, Sweep};
use crate::unity::{Local, Object, pose_rotation};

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

    pub fn middle_and_half(&self, place: &Transform) -> (Vec3, Vec3) {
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
    pub is_trigger: bool,
    pub hears_lasting_touches: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Pair {
    pub(crate) id: Option<usize>,
    pub(crate) id_until_now: Option<usize>,
    pub(crate) born: u64,
    manifold: Manifold,
    pub(crate) turn: usize,
    pub(crate) patches: Vec<Patch>,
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

#[derive(Clone, Default)]
struct PairWork {
    near: Vec<Early>,
    keys: Vec<Key>,
    minded: BTreeSet<Key>,
    listed: Vec<Key>,
}

#[derive(Clone, Default)]
struct StepWork {
    poses: Vec<Transform>,
    sleepers: Vec<usize>,
    movers: Vec<Mover>,
    neighbours: Vec<u32>,
}

#[derive(Clone, Copy)]
pub(crate) struct MetInFlight {
    pub key: Key,
    pub born: u64,
    pub bodies: [Option<BodyId>; 2],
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
    pub(crate) led_by_their_objects: BTreeSet<BodyId>,
    pub(crate) bodies_elsewhere: usize,
    pub(crate) are_held_elsewhere: bool,
    pub shapes: Vec<Shape>,
    pub joints: Vec<Joint>,
    pub(crate) joint_ids: Vec<JointId>,
    pub(crate) joints_made: usize,
    pub(crate) pulls: Vec<(JointId, f32)>,
    pub(crate) pairs: BTreeMap<(usize, usize), Pair>,
    pub(crate) touched: Vec<Touched>,
    pub(crate) lasting: Lasting,
    pub(crate) pair_ids: Ids,
    pub(crate) body_ids: Ids,
    pub(crate) bodies_made: usize,
    pub(crate) made_as: Vec<usize>,
    pub(crate) shapes_of_bodies: Vec<Vec<ShapeId>>,
    pub(crate) numbers: Ids,
    pub(crate) body_numbers: Vec<Option<usize>>,
    pub(crate) fixed_numbers: BTreeMap<usize, usize>,
    pub(crate) leaving_numbers: Vec<usize>,
    pub(crate) shape_ids: Ids,
    pub(crate) shape_numbers: Vec<usize>,
    pub(crate) free_shape_numbers: Ids,
    pub(crate) shapes_made: usize,
    pub(crate) shapes_made_as: Vec<usize>,
    pub(crate) reach: Reach,
    pub(crate) sweep: Sweep,
    pub(crate) groups: Groups,
    pub(crate) new_links: Vec<(JointId, Bodies)>,
    pub(crate) lists: Lists,
    pub(crate) filtered_again: BTreeMap<Key, usize>,
    pub(crate) filtered_anew: Vec<(ShapeId, Key)>,
    pub(crate) new_shapes: Vec<ShapeId>,
    pub(crate) are_bodies_here: Vec<bool>,
    pub(crate) are_shapes_here: Vec<bool>,
    pub(crate) leaving_bodies: Vec<BodyId>,
    pub(crate) leaving_shapes: Vec<ShapeId>,
    pub(crate) leaving_shape_numbers: Vec<usize>,
    pub(crate) lost: Vec<Hold>,
    parted: Vec<[BodyId; 2]>,
    pub(crate) met_early: Vec<Early>,
    pub(crate) met_in_flight: Vec<MetInFlight>,
    pairs_made: u64,
    pub(crate) queries: Queries,
    chains: Chains,
    pub(crate) workspace: Option<Box<Workspace>>,
    pair_work: PairWork,
    step_work: StepWork,
}

pub(crate) type Key = (ShapeId, ShapeId);

const NUMBERS_GIVEN_BACK: usize = 1418;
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
            led_by_their_objects: BTreeSet::new(),
            bodies_elsewhere: 0,
            are_held_elsewhere: false,
            shapes: vec![],
            joints: vec![],
            joint_ids: vec![],
            joints_made: 0,
            pulls: vec![],
            pairs: BTreeMap::new(),
            touched: vec![],
            lasting: Lasting::default(),
            pair_ids: Ids::default(),
            body_ids: Ids::default(),
            bodies_made: 0,
            made_as: vec![],
            shapes_of_bodies: vec![],
            numbers: Ids::all_given_back(NUMBERS_GIVEN_BACK),
            body_numbers: vec![],
            fixed_numbers: BTreeMap::new(),
            leaving_numbers: vec![],
            shape_ids: Ids::default(),
            shape_numbers: vec![],
            free_shape_numbers: Ids::default(),
            shapes_made: 0,
            shapes_made_as: vec![],
            reach: Reach::default(),
            sweep: Sweep::default(),
            groups: Groups::default(),
            new_links: vec![],
            lists: Lists::default(),
            filtered_again: BTreeMap::new(),
            filtered_anew: vec![],
            new_shapes: vec![],
            are_bodies_here: vec![],
            are_shapes_here: vec![],
            leaving_bodies: vec![],
            leaving_shapes: vec![],
            leaving_shape_numbers: vec![],
            lost: vec![],
            parted: vec![],
            met_early: vec![],
            met_in_flight: vec![],
            pairs_made: 0,
            queries: Queries::default(),
            chains: Chains::default(),
            workspace: None,
            pair_work: PairWork::default(),
            step_work: StepWork::default(),
        }
    }

    pub fn touches(&self) -> &[Touched] {
        &self.touched
    }

    fn take_step_work(&mut self) -> StepWork {
        let mut work = std::mem::take(&mut self.step_work);
        work.poses.clear();
        work.sleepers.clear();
        work.movers.clear();
        work.neighbours.clear();
        work
    }

    fn restore_step_work(&mut self, work: StepWork) {
        self.step_work = work;
    }

    pub fn step(&mut self) {
        let StepWork { mut poses, mut sleepers, mut movers, mut neighbours } = self.take_step_work();
        self.note_where_everyone_was();
        self.lasting.count_all();
        let hanging = self.hanging();
        let held = self.locked_centers();
        let misplaced = self.places_from_the_center_before();
        self.new_shapes.sort_unstable_by_key(|shape| self.shape_numbers[*shape]);
        let created = std::mem::take(&mut self.new_shapes);
        let early = std::mem::take(&mut self.met_early);
        self.number_who_was_woken();
        self.find_pairs(&created, early);
        poses.extend_from_slice(self.reach.poses());
        for (shape, place) in misplaced {
            poses[shape] = place;
        }
        let rested = self.resting();
        let is_in_a_sleeping_group = |body: &usize| self.bodies[*body].sleep.asleep && rested[*body];
        sleepers.extend((0..self.bodies.len()).filter(is_in_a_sleeping_group));
        let idle = self.find_contacts(&poses);
        let resting = self.wake_who_is_touched(idle, &poses, &sleepers);
        let Settings { gravity, step_seconds, .. } = self.settings;
        for (body, resting) in self.bodies.iter_mut().zip(resting) {
            body.sleep.asleep = resting;
            if resting {
                (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
            } else if !body.is_kinematic {
                body.apply_forces(gravity, step_seconds);
            }
        }
        self.speed_up_the_led();
        let is_swept = !self.reach.continuous.is_empty();
        let starts: Vec<Transform> = self.bodies.iter().filter(|_| is_swept).map(|body| body.center_to_world).collect();
        movers.extend(self.bodies.iter().map(mover));
        let mut constraints = self.constraints(&movers);
        let mut motions = std::mem::take(&mut constraints.motions);
        motions.follow(self.bodies.iter().map(|body| Motion { velocity: body.velocity, spin: body.spin }));
        let Settings { position_iterations, velocity_iterations, .. } = self.settings;
        for left in (1..=position_iterations).rev() {
            constraints.solver.solve(&mut motions, left <= FRICTION_ITERATIONS);
        }
        constraints.solver.drop_bias();
        self.neighbours(&mut neighbours);
        for ((id, body), neighbours) in self.bodies.iter_mut().enumerate().zip(neighbours.iter().copied()) {
            if body.sleep.asleep || body.is_kinematic {
                continue;
            }
            let motion = motions.of(id);
            let motion = Motion { velocity: motion.velocity.flushed(), spin: motion.spin.flushed() };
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
        for _ in 0..velocity_iterations {
            constraints.solver.solve(&mut motions, true);
        }
        self.pulls.clear();
        let pulls = constraints.solver.pulls();
        self.pulls.extend(pulls.map(|(joint, pull)| (self.joint_ids[joint], pull.magnitude() / step_seconds)));
        self.keep_the_anchors(constraints.solver.take_touches());
        self.project_joints(&constraints.frames_in_centers);
        self.reach_the_targets();
        self.index_after_a_step();
        self.note_touches();
        self.find_pairs_after_the_step();
        for (id, body) in self.bodies.iter_mut().enumerate() {
            if !body.sleep.asleep && !body.is_kinematic {
                let motion = motions.of(id);
                (body.velocity, body.spin) = (body.locks.moving(motion.velocity), motion.spin);
            }
        }
        for (body, Motion { velocity, .. }) in self.stop_what_flies_through(&starts, &motions) {
            self.bodies[body].velocity = self.bodies[body].locks.moving(velocity);
        }
        self.put_back_on_locked_axes(held);
        self.follow_what_they_hang_from(hanging);
        self.take_objects_along();
        self.show_who_was_woken();
        self.forget_who_sleeps();
        self.wake_who_was_left();
        constraints.motions = motions;
        self.workspace = Some(constraints);
        self.restore_step_work(StepWork { poses, sleepers, movers, neighbours });
    }

    fn wake_who_is_touched(&mut self, idle: Vec<Key>, poses: &[Transform], sleepers: &[BodyId]) -> Vec<bool> {
        let resting_at_first = self.resting();
        self.give_back_ids_of_sleepers(&resting_at_first);
        let has_no_number = |key: &Key| self.pairs.get(key).is_some_and(|pair| pair.id.is_none());
        let mut listed_last = self.groups.members_of_whole_groups_with(has_no_number);
        listed_last.retain(|body| !resting_at_first[*body]);
        let resting = self.wake(idle, poses);
        listed_last.extend(sleepers.iter().filter(|body| resting_at_first[**body] && !resting[**body]));
        self.groups.note_who_is_listed_last(listed_last);
        resting
    }

    fn project_joints(&mut self, frames_in_centers: &[[Transform; 2]]) {
        if self.joints.iter().all(|joint| joint.projection_distance.is_none()) {
            return;
        }
        let mut chains = std::mem::take(&mut self.chains);
        let hinge = |joint: &Joint| Hinge {
            bodies: joint.bodies,
            movable: self.movable_of(&joint.bodies),
            is_pulled: joint.projection_distance.is_some(),
        };
        chains.follow(self.joints.iter().map(hinge), self.bodies.len());
        let mut places: Vec<Transform> = self.bodies.iter().map(|body| body.center_to_world).collect();
        let holds = |joint: usize| {
            self.joints[joint].break_force.is_none_or(|most| self.pull_on(self.joint_ids[joint]) <= most)
        };
        chains.project(&self.joints, frames_in_centers, &mut places, holds);
        self.chains = chains;
        for (body, place) in self.bodies.iter_mut().zip(places) {
            body.center_to_world = place;
        }
    }

    fn keep_the_anchors(&mut self, touches: impl Iterator<Item = Touch>) {
        for Touch { keys, patches } in touches {
            for key in keys {
                if let Some(pair) = self.pairs.get_mut(&key) {
                    pair.patches.clone_from(&patches);
                }
            }
        }
    }

    fn put_back_on_locked_axes(&mut self, held: Vec<(BodyId, Vec3)>) {
        let mut placed = BTreeSet::new();
        for (id, held) in held {
            if !self.sleeps(id) && !self.was_left_alone(id) {
                self.bodies[id].keep_locked(held);
                self.body_was_placed(id);
                placed.insert(id);
            }
        }
        if !placed.is_empty() {
            self.forget_what_touched(|body| placed.contains(&body));
        }
    }

    /// Unity keeps its bodies in lists by how deep their objects hang, new ones last, and goes through them in that order.
    fn locked_centers(&mut self) -> Vec<(BodyId, Vec3)> {
        let is_locked = |body: &Body| body.locks != Locks::default();
        let center = |(id, body): (BodyId, &Body)| {
            (id, body.held_center(self.parents.get(&id), self.stored_places.get(&id).copied()))
        };
        let mut centers: Vec<(BodyId, Vec3)> =
            self.bodies.iter().enumerate().filter(|(_, body)| is_locked(body)).map(center).collect();
        centers.sort_unstable_by_key(|(id, _)| (self.parents.get(id).map_or(0, Object::depth), self.made_as[*id]));
        self.take_objects_along();
        centers
    }

    fn take_objects_along(&mut self) {
        let moved: Vec<BodyId> =
            self.stored_places.keys().filter(|body| self.takes_its_object_along(**body)).copied().collect();
        for body in moved {
            self.stored_places.remove(&body);
        }
    }

    /// After a step the engine writes the places of the bodies it moved itself. What is held or sleeps stays where it was
    /// shown last, also between two steps.
    pub fn takes_its_object_along(&self, body: BodyId) -> bool {
        !self.bodies[body].is_kinematic && !self.bodies[body].sleep.asleep
    }

    fn hanging(&self) -> Vec<(BodyId, BodyId, Local)> {
        let place = |body: &BodyId| {
            let stored = self.stored_places.get(body).copied();
            stored.unwrap_or_else(|| self.parents[body].local(&self.bodies[*body].pose(), UNIT))
        };
        self.hangs_from.iter().map(|(body, above)| (*body, *above, place(body))).collect()
    }

    /// While the engine puts the objects of its bodies where they are, a body hears that its parent moved only when it
    /// sleeps. That moves it along by this one step and wakes it.
    fn follow_what_they_hang_from(&mut self, hanging: Vec<(BodyId, BodyId, Local)>) {
        for (body, above, local) in hanging {
            let before = &self.parents[&body];
            let moved = before.moved_to(&self.bodies[above].pose());
            let own = &self.bodies[body];
            let hears_of_it = || moved != *before || self.smoothing.has(above);
            let is_carried = own.sleep.asleep && !self.bodies[above].sleep.asleep && hears_of_it();
            let is_put_back = own.locks != Locks::default() && (is_carried || !own.sleep.asleep);
            if !own.is_kinematic && (is_carried || is_put_back) {
                let there = moved.place_of_a_child(local);
                if is_carried {
                    self.place(body, &Transform { rotation: pose_rotation(there.rotation), ..there });
                }
                if is_put_back {
                    let own = &mut self.bodies[body];
                    own.keep_locked(there.point(own.center_in_body.position));
                }
            }
            self.parents.insert(body, moved);
        }
    }

    pub fn place(&mut self, body: BodyId, pose: &Transform) {
        self.bodies[body].set_pose(pose);
        self.bodies[body].center_before = None;
        self.stored_places.remove(&body);
        if !self.bodies[body].is_kinematic {
            self.start_smoothing_over(body);
        }
        self.body_was_placed(body);
        self.bodies[body].sleep.disturb();
        self.forget_what_touched(|own| own == body);
    }

    /// Unity gives a body that it weighs its place anew, and then the engine forgets what the body touched.
    pub fn weigh(&mut self, body: BodyId, balance: &Balance, object: &Transform) {
        if !self.bodies[body].is_kinematic {
            self.bodies[body].weigh(balance, object);
            self.forget_what_touched(|own| own == body);
            if self.bodies[body].locks != Locks::default() {
                self.body_was_placed(body);
            }
        }
    }

    pub(crate) fn forget_what_touched(&mut self, is_meant: impl Fn(BodyId) -> bool) {
        for (key, pair) in &mut self.pairs {
            if [key.0, key.1].iter().any(|shape| self.shapes[*shape].body.is_some_and(&is_meant)) {
                pair.forget();
            }
        }
    }

    fn neighbours(&self, count: &mut Vec<u32>) {
        count.clear();
        count.resize(self.bodies.len(), 0);
        for (first, second) in self.pairs.keys() {
            let bodies = [first, second].into_iter().filter_map(|shape| self.movable(*shape));
            for body in bodies {
                count[body] += 1;
            }
        }
        for body in self.joints.iter().flat_map(|joint| joint.bodies).flatten() {
            count[body] += 1;
        }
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

    fn find_pairs_after_the_step(&mut self) {
        let shapes = (&self.shapes[..], &self.shapes_of_bodies[..]);
        let has_moved = self.reach.follow_the_bodies(&self.bodies, shapes, self.settings.contact_offset);
        self.pair_up(has_moved, &[], vec![]);
    }

    fn find_pairs(&mut self, created: &[usize], early: Vec<Early>) {
        let has_moved = self.reach.follow(&self.bodies, &self.shapes, self.settings.contact_offset);
        self.pair_up(has_moved, created, early);
    }

    fn pair_up(&mut self, has_moved: bool, created: &[usize], mut early: Vec<Early>) {
        let body_of = |shape: usize| self.shapes[shape].body;
        let Changes { met, lost } = if has_moved || !created.is_empty() {
            self.sweep.update(self.reach.bounds(), body_of, created)
        } else {
            Changes::default()
        };
        let filtered_again = std::mem::take(&mut self.filtered_again);
        early.sort_by_key(|early| filtered_again.get(&sorted(early.key)).copied().unwrap_or(usize::MAX));
        let mut near = std::mem::take(&mut self.pair_work.near);
        let mut keys = std::mem::take(&mut self.pair_work.keys);
        let mut minded = std::mem::take(&mut self.pair_work.minded);
        let mut listed = std::mem::take(&mut self.pair_work.listed);
        near.clear();
        keys.clear();
        minded.clear();
        listed.clear();
        near.extend(early);
        near.extend(met.into_iter().map(Early::new));
        keys.extend(near.iter().map(|early| early.key));
        minded.extend(self.minded(&keys));
        for Early { key, id, has_met_before, was_a_pair } in near.iter().cloned() {
            self.pairs_made += 1;
            let born = self.pairs_made;
            let is_moving = self.movable(key.0).or(self.movable(key.1)).is_some();
            let key = self.moving_first(key);
            let collides = is_moving && minded.contains(&key);
            if !self.is_listed(key) {
                listed.push(key);
            } else if collides != was_a_pair {
                self.convert(key, collides);
            }
            if collides {
                let id = Some(id.unwrap_or_else(|| self.pair_ids.take()));
                let pair = Pair { id, born, has_met_before, ..Pair::default() };
                self.pairs.insert(key, pair);
                continue;
            }
            if has_met_before {
                self.lose(key);
            }
            if let Some(id) = id {
                self.pair_ids.give_back(id);
            }
        }
        self.list(&listed);
        self.leave(&lost);
        self.pair_work.near = near;
        self.pair_work.keys = keys;
        self.pair_work.minded = minded;
        self.pair_work.listed = listed;
    }

    /// The engine keeps the place of a shape as long as the shape has a pair, and moves it along by the center from before
    /// the body was weighed. Only a shape without any pair at the start of the step gets its place anew.
    fn places_from_the_center_before(&mut self) -> Vec<(usize, Transform)> {
        let is_left = |key: &Key| self.met_early.iter().any(|early| early.key == *key && early.id.is_some());
        let filtered_anew: Vec<ShapeId> =
            self.filtered_anew.iter().filter(|(_, key)| is_left(key)).map(|(shape, _)| *shape).collect();
        self.filtered_anew.clear();
        if self.bodies.iter().all(|body| body.center_before.is_none()) {
            return vec![];
        }
        let active =
            self.pairs.keys().filter(|key| !is_idle(&self.shapes, &self.bodies, key)).flat_map(|key| [key.0, key.1]);
        let paired: BTreeSet<usize> = active.chain(filtered_anew).collect();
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
        let (mut idle, mut active) = (Vec::new(), Vec::new());
        for (key, pair) in &mut self.pairs {
            if is_idle(&self.shapes, &self.bodies, key) {
                pair.has_just_met = false;
                idle.push(*key);
            } else {
                active.push(*key);
            }
        }
        self.touch(&active, poses, true);
        self.free_what_left();
        idle
    }

    fn touch(&mut self, keys: &[Key], poses: &[Transform], is_first_this_step: bool) {
        let reach = self.settings.contact_offset + self.settings.contact_offset;
        let (mut met, mut parted) = (Vec::new(), Vec::new());
        self.number(keys);
        let mut wanted = keys.iter().peekable();
        for (key, pair) in &mut self.pairs {
            while wanted.next_if(|own| *own < key).is_some() {}
            if wanted.next_if_eq(&key).is_none() {
                continue;
            }
            let forms = [&self.shapes[key.0].form, &self.shapes[key.1].form];
            let touched = !pair.contacts.is_empty() || std::mem::take(&mut pair.has_met_before);
            pair.contacts = contacts::between(&mut pair.manifold, forms, [&poses[key.0], &poses[key.1]], reach);
            pair.has_just_met = !touched;
            match (touched, pair.contacts.is_empty()) {
                (false, false) => met.push((pair.id, *key)),
                (true, true) => parted.push(*key),
                _ => {}
            }
        }
        for key in parted {
            self.lose(key);
        }
        met.sort_unstable();
        let mut gone = Vec::new();
        if is_first_this_step {
            let in_flight = std::mem::take(&mut self.met_in_flight);
            let is_there = |own: &MetInFlight| self.pairs.get(&own.key).is_some_and(|pair| pair.born == own.born);
            let (there, not_there): (Vec<_>, Vec<_>) = in_flight.into_iter().partition(is_there);
            let still = there.into_iter().filter(|own| !self.pairs[&own.key].contacts.is_empty());
            met.splice(0..0, still.map(|own| (None, own.key)).collect::<Vec<_>>());
            gone.extend(not_there.into_iter().flat_map(|own| own.bodies).flatten());
        }
        self.regroup(&met, &gone, is_first_this_step);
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

    pub(crate) fn number_who_was_woken(&mut self) {
        let bodies = self.bodies.iter_mut().enumerate();
        let mut woken: Vec<(u64, BodyId)> =
            bodies.filter_map(|(id, body)| Some((body.sleep.woken_since_the_last_step()?, id))).collect();
        woken.sort_unstable();
        self.number_what_is_shared_by(woken.into_iter().map(|(_, body)| body));
    }

    fn number_what_is_shared_by(&mut self, bodies: impl IntoIterator<Item = BodyId>) {
        for body in bodies {
            for key in self.lists.of(Owner::Body(body)) {
                let key = self.moving_first(key);
                if let Some(pair) = self.pairs.get_mut(&key).filter(|pair| pair.id.is_none()) {
                    pair.id = Some(self.pair_ids.take());
                }
            }
        }
    }

    /// The engine switches a body off that falls asleep, and then goes through what the body shares with others.
    fn give_back_ids_of_sleepers(&mut self, resting: &[bool]) {
        let bodies = |key: &Key| [key.0, key.1].into_iter().filter_map(|shape| self.movable(shape));
        let rests = |key: &Key| bodies(key).all(|body| resting[body]);
        let tired = self.pairs.iter().filter(|(key, pair)| pair.id.is_some() && rests(key)).map(|(key, _)| *key);
        let tired: BTreeSet<Key> = tired.collect();
        if tired.is_empty() {
            return;
        }
        let mut is_off: Vec<bool> = self.bodies.iter().map(|body| body.sleep.asleep).collect();
        let mut given_up = Vec::with_capacity(tired.len());
        for body in self.groups.members_from_the_last().filter(|body| resting[*body]) {
            is_off[body] = true;
            let shared = self.lists.of(Owner::Body(body)).into_iter().map(|key| self.moving_first(key));
            given_up.extend(shared.filter(|key| tired.contains(key) && bodies(key).all(|body| is_off[body])));
        }
        for key in given_up {
            let Some(pair) = self.pairs.get_mut(&key) else { continue };
            let Some(id) = pair.id.take() else { continue };
            pair.id_until_now = Some(id);
            self.pair_ids.give_back(id);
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

    fn resting(&self) -> Vec<bool> {
        let mut is_awake = vec![false; self.groups.ids_until_now()];
        for (id, body) in self.bodies.iter().enumerate() {
            if !body.is_kinematic
                && !body.sleep.is_due()
                && let Some(group) = self.groups.of(id)
            {
                is_awake[group] = true;
            }
        }
        (0..self.bodies.len()).map(|body| self.groups.of(body).is_none_or(|group| !is_awake[group])).collect()
    }

    /// The engine looks again at the touches that bodies had when they fell asleep as soon as they wake, but at pairs that
    /// did not touch only from the next step on.
    fn wake(&mut self, mut idle: Vec<Key>, poses: &[Transform]) -> Vec<bool> {
        let resting = self.resting();
        let wakes = |shape: usize| self.movable(shape).is_some_and(|body| !resting[body]);
        idle.retain(|key| wakes(key.0) || wakes(key.1));
        if idle.is_empty() {
            return resting;
        }
        let mut who_wakes: Vec<BodyId> = self.groups.members_from_the_last().collect();
        who_wakes.retain(|body| self.bodies[*body].sleep.asleep && !resting[*body]);
        self.number_what_is_shared_by(who_wakes.into_iter().rev());
        self.number(&idle);
        idle.retain(|key| self.pairs.get(key).is_some_and(|pair| !pair.contacts.is_empty()));
        self.touch(&idle, poses, false);
        self.resting()
    }

    fn forget_who_sleeps(&mut self) {
        let idle = self.pairs.iter_mut().filter(|(key, _)| is_idle(&self.shapes, &self.bodies, key));
        idle.for_each(|(_, pair)| pair.forget());
    }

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

    pub(crate) fn do_layers_meet(&self, one: u8, other: u8) -> bool {
        self.layers_met[one as usize % 32] >> (other % 32) & 1 == 1
    }

    pub(crate) fn minded(&self, near: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let are_kept_apart = |a: usize, b: usize| {
            let joins = |joint: &Joint| joint.bodies == [Some(a), Some(b)] || joint.bodies == [Some(b), Some(a)];
            self.joints.iter().any(|joint| !joint.bodies_collide && joins(joint))
        };
        let minded = |(first, second): &&(usize, usize)| {
            let (one, other) = (&self.shapes[*first], &self.shapes[*second]);
            !one.is_trigger
                && !other.is_trigger
                && self.do_layers_meet(one.layer, other.layer)
                && !one.body.zip(other.body).is_some_and(|(a, b)| are_kept_apart(a, b))
        };
        near.iter().filter(minded).map(|key| self.moving_first(*key)).collect()
    }

    pub(crate) fn moving_first(&self, (first, second): (usize, usize)) -> (usize, usize) {
        match [first, second].map(|shape| self.shapes[shape].body) {
            [None, Some(_)] => (second, first),
            [Some(one), Some(other)] if self.body_numbers[one] < self.body_numbers[other] => (second, first),
            _ => (first, second),
        }
    }

    fn leave(&mut self, lost: &[Key]) {
        for key in lost {
            let key = self.moving_first(*key);
            self.unlist(key);
            let Some(pair) = self.pairs.remove(&key) else { continue };
            self.lasting.end(&key);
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

    fn regroup(&mut self, met: &[(Option<usize>, Key)], met_and_gone: &[BodyId], is_first_this_step: bool) {
        let (new_links, lost) = (std::mem::take(&mut self.new_links), std::mem::take(&mut self.lost));
        let joined = new_links.iter().map(|(id, bodies)| self.link(Hold::Joint(*id), *bodies));
        let touching = met
            .iter()
            .map(|(_, key)| self.link(Hold::Touch(*key), [key.0, key.1].map(|shape| self.shapes[shape].body)));
        let has_gone = |link: &Link| matches!(link.hold, Hold::Joint(_)) && lost.contains(&link.hold);
        let (passing, links): (Vec<Link>, Vec<Link>) = joined.chain(touching).partition(has_gone);
        self.groups.meet_at_the_held();
        self.groups.make_room(self.held_bodies(), &links, &lost);
        let mut changed = self.groups.drop_links(&lost);
        changed.extend(passing.iter().flat_map(|link| link.bodies).flatten().chain(met_and_gone.iter().copied()));
        self.groups.remove_bodies(&self.leaving_bodies);
        self.groups.make_ids();
        self.groups.connect(&links);
        if is_first_this_step {
            let is_led = |body: usize| self.targets.contains_key(&body) || self.settling.contains_key(&body);
            let is_up = |body: &Body| !body.sleep.asleep || !body.is_kinematic && !body.sleep.is_due();
            changed.extend(self.groups.lean_on_held_bodies(|body| is_up(&self.bodies[body]) || is_led(body)));
        }
        self.groups.build_again_around(&changed);
        for (turn, key) in self.groups.touches() {
            if let Some(pair) = self.pairs.get_mut(&key) {
                pair.turn = turn;
            }
        }
    }
}

impl Pair {
    pub(crate) fn forget(&mut self) {
        (self.manifold, self.patches) = (Manifold::default(), vec![]);
    }
}

fn is_idle(shapes: &[Shape], bodies: &[Body], key: &Key) -> bool {
    [key.0, key.1].iter().filter_map(|shape| shapes[*shape].body).all(|body| {
        let body = &bodies[body];
        body.is_kinematic || body.sleep.asleep && body.sleep.is_due()
    })
}
