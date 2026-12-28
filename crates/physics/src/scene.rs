use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::body::Body;
use crate::bounds::Bounds;
use crate::boxes;
use crate::capsule::{self, Capsule};
use crate::constraint::{Arithmetic, Constraint, Motion, Mover, Rates};
use crate::friction::{self, Matched, Patch, Surface};
use crate::groups::{Groups, Ids};
use crate::hull::Solid;
use crate::joint::Joint;
use crate::manifold::{Contact, Manifold};
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::population::{JointId, ShapeId};
use crate::projection::{self, Link};
use crate::round;
use crate::rounds::{Bodies, in_rounds};
use crate::rows::Rows;
use crate::sleep::Moving;
use crate::solids;
use crate::sweep::{Changes, Sweep};
use crate::unity::Object;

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

    fn bounds(&self, place: &Transform, contact_offset: f32) -> Bounds {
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
    manifold: Manifold,
    patch: Option<Patch>,
    pub(crate) contacts: Vec<Contact>,
}

#[derive(Clone)]
pub struct Scene {
    pub settings: Settings,
    pub layers_met: [u32; 32],
    pub bodies: Vec<Body>,
    pub parents: BTreeMap<BodyId, Object>,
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
    pub(crate) grouped_joints: usize,
    pub(crate) new_shapes: Vec<ShapeId>,
    pub(crate) gone_bodies: BTreeSet<BodyId>,
    pub(crate) gone_shapes: BTreeSet<ShapeId>,
    pub(crate) leaving_bodies: Vec<BodyId>,
    pub(crate) leaving_shapes: Vec<ShapeId>,
    pub(crate) parted_early: Vec<Parted>,
    pub(crate) met_early: Vec<(ShapeId, ShapeId)>,
    pairs_made: u64,
}

type Met = (usize, Bodies);
pub(crate) type Parted = [usize; 2];

struct Touching<'a> {
    id: usize,
    key: (usize, usize),
    bodies: Bodies,
    sides: [&'a Mover; 2],
    contacts: &'a [Contact],
    patch: Matched,
    surface: Surface,
}

enum Task {
    Contact((usize, usize), Constraint, Patch),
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
            grouped_joints: 0,
            new_shapes: vec![],
            gone_bodies: BTreeSet::new(),
            gone_shapes: BTreeSet::new(),
            leaving_bodies: vec![],
            leaving_shapes: vec![],
            parted_early: vec![],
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
        let held = self.place_held_bodies_again();
        self.find_contacts();
        let Settings { gravity, step_seconds, .. } = self.settings;
        let awake: BTreeSet<usize> = (0..self.bodies.len())
            .filter(|body| !self.bodies[*body].sleep.is_due())
            .filter_map(|body| self.groups.of(body))
            .collect();
        let rests = |body: BodyId| self.groups.of(body).is_none_or(|group| !awake.contains(&group));
        let resting: Vec<bool> = (0..self.bodies.len()).map(rests).collect();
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
                body.hold_at(held);
            }
        }
        for _ in 0..velocity_iterations {
            solve_all(&mut constraints, &mut motions, true);
        }
        self.pulls.clear();
        for task in constraints {
            match task {
                Task::Contact(key, constraint, patch) => {
                    if let Some(pair) = self.pairs.get_mut(&key) {
                        pair.patch = Some(Patch { broken: constraint.broken, ..patch });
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

    fn project_joints(&mut self) {
        if self.joints.iter().all(|joint| joint.projection_distance.is_none()) {
            return;
        }
        let links: Vec<Link> = self.joints.iter().map(|joint| Link { joint, sides: self.movable_of(joint) }).collect();
        let mut places: Vec<Transform> = self.bodies.iter().map(|body| body.center_to_world).collect();
        projection::project(&links, &mut places);
        for (body, place) in self.bodies.iter_mut().zip(places) {
            body.center_to_world = place;
        }
    }

    /// The engine forgets the contacts of a body that was moved from outside, even by nothing.
    fn place_held_bodies_again(&mut self) -> BTreeMap<BodyId, Vec3> {
        let is_held = |body: &Body| body.locks.hold_a_place() && !body.sleep.asleep;
        let bodies = self.bodies.iter_mut().enumerate().filter(|(_, body)| is_held(body));
        let held = bodies.map(|(id, body)| (id, body.place_again(self.parents.get(&id)))).collect();
        for (key, pair) in &mut self.pairs {
            let bodies = [key.0, key.1].into_iter().filter_map(|shape| self.shapes[shape].body);
            if bodies.map(|body| &self.bodies[body]).any(is_held) {
                (pair.manifold, pair.patch) = (Manifold::default(), None);
            }
        }
        held
    }

    /// The engine forgets the contacts of a body that was moved from outside, and the spin if it holds its rotation.
    pub fn place(&mut self, body: BodyId, pose: &Transform) {
        self.bodies[body].set_pose(pose);
        if self.bodies[body].locks.rotation.contains(&true) {
            self.bodies[body].spin = Vec3::ZERO;
        }
        self.bodies[body].sleep.disturb();
        for (key, pair) in &mut self.pairs {
            if [key.0, key.1].iter().any(|shape| self.shapes[*shape].body == Some(body)) {
                (pair.manifold, pair.patch) = (Manifold::default(), None);
            }
        }
    }

    fn neighbours(&self) -> Vec<u32> {
        let mut count = vec![0; self.bodies.len()];
        for (first, second) in self.pairs.keys() {
            for body in [first, second].into_iter().filter_map(|shape| self.movable(*shape)) {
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

    pub(crate) fn movable_of(&self, joint: &Joint) -> Bodies {
        joint.bodies.map(|body| body.filter(|body| !self.bodies[*body].is_kinematic))
    }

    fn pose_of(&self, shape: &Shape) -> Transform {
        shape.body.map_or(shape.place, |body| self.bodies[body].pose().child(&shape.place))
    }

    fn find_contacts(&mut self) {
        let offset = self.settings.contact_offset;
        let poses: Vec<Transform> = self.shapes.iter().map(|shape| self.pose_of(shape)).collect();
        let bounds: Vec<Bounds> =
            self.shapes.iter().zip(&poses).map(|(shape, pose)| shape.form.bounds(pose, offset)).collect();
        let bodies: Vec<Option<BodyId>> = (0..self.shapes.len()).map(|shape| self.movable(shape)).collect();
        let created = std::mem::take(&mut self.new_shapes);
        let Changes { met: near, lost } = self.sweep.update(&bounds, &bodies, &created);
        let early = std::mem::take(&mut self.met_early);
        for key in self.minded(&[early, near].concat()) {
            self.pairs_made += 1;
            self.pairs.insert(key, Pair { id: self.pair_ids.take(), born: self.pairs_made, ..Pair::default() });
        }
        let mut parted = std::mem::take(&mut self.parted_early);
        let (torn, mut lifted) = self.leave(&lost);
        parted.extend(torn);
        let mut met = Vec::new();
        for (key, pair) in &mut self.pairs {
            let (one, other) = (&self.shapes[key.0], &self.shapes[key.1]);
            let touched = !pair.contacts.is_empty();
            let places = [&poses[key.0], &poses[key.1]];
            pair.contacts = between(pair, [&one.form, &other.form], places, offset + offset);
            let touches = !pair.contacts.is_empty();
            let moving = [bodies[key.0], bodies[key.1]];
            match (touches, moving) {
                (true, _) if !touched => met.push((pair.id, moving)),
                (false, [Some(a), Some(b)]) if touched => parted.push([a, b]),
                (false, [Some(body), None] | [None, Some(body)]) if touched => lifted.push(body),
                _ => {}
            }
        }
        self.regroup(met, &parted, &lifted);
        self.free_what_left();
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

    fn leave(&mut self, lost: &[(usize, usize)]) -> (Vec<Parted>, Vec<BodyId>) {
        let (mut parted, mut lifted) = (Vec::new(), Vec::new());
        for key in lost {
            let key = self.moving_first(*key);
            let Some(pair) = self.pairs.remove(&key) else { continue };
            self.pair_ids.give_back(pair.id);
            let moving = [self.movable(key.0), self.movable(key.1)];
            match moving {
                [Some(a), Some(b)] if !pair.contacts.is_empty() => parted.push([a, b]),
                [Some(body), None] | [None, Some(body)] => {
                    lifted.extend((!pair.contacts.is_empty()).then_some(body));
                    self.bodies[body].sleep.disturb();
                }
                _ => {}
            }
        }
        (parted, lifted)
    }

    fn regroup(&mut self, mut met: Vec<Met>, parted: &[Parted], lifted: &[BodyId]) {
        met.sort_unstable();
        let joined = self.joints[self.grouped_joints..].iter().map(|joint| self.movable_of(joint));
        let older_first = |(_, mut bodies): Met| {
            bodies.sort_unstable();
            bodies
        };
        let connected: Vec<Bodies> = joined.chain(met.into_iter().map(older_first)).collect();
        self.grouped_joints = self.joints.len();
        self.groups.connect(&connected);
        if parted.is_empty() && lifted.is_empty() {
            return;
        }
        let touching = self.pairs.iter().filter(|(_, pair)| !pair.contacts.is_empty());
        let touching = touching.map(|(key, _)| [key.0, key.1].map(|shape| self.movable(shape)));
        let held = self.joints.iter().map(|joint| self.movable_of(joint));
        let both = |bodies: Bodies| if let [Some(a), Some(b)] = bodies { Some([a, b]) } else { None };
        let links: Vec<[usize; 2]> = touching.chain(held).filter_map(both).collect();
        self.groups.part(parted, lifted, &links);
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
        let held: Vec<Bodies> = self.joints.iter().map(|joint| self.movable_of(joint)).collect();
        let mut found = Vec::new();
        for (key, pair) in &mut self.pairs {
            if pair.contacts.is_empty() {
                pair.patch = None;
                continue;
            }
            let shapes = [&self.shapes[key.0], &self.shapes[key.1]];
            let bodies = shapes.map(|shape| shape.body.filter(|body| !self.bodies[*body].is_kinematic));
            if bodies.iter().flatten().all(|body| self.bodies[*body].sleep.asleep) {
                continue;
            }
            let sides = shapes.map(|shape| shape.body.map_or(&ground, |body| &movers[body]));
            let centers = [&sides[0].center, &sides[1].center];
            let patch = friction::matched(pair.patch.as_ref(), &pair.contacts, centers);
            let surface = shapes[0].surface.with(shapes[1].surface);
            found.push(Touching { id: pair.id, key: *key, bodies, sides, contacts: &pair.contacts, patch, surface });
        }

        let turns = self.groups.turns();
        let turn = |bodies: &Bodies| match *bodies {
            [Some(a), Some(b)] => Some((turns[a.max(b)], turns[a.min(b)].1)),
            [Some(body), None] | [None, Some(body)] => Some((turns[body], usize::MAX)),
            [None, None] => None,
        };
        found.sort_by_cached_key(|touching| (turn(&touching.bodies), touching.id));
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
                                (own, joint.rows(bodies, sides, step_seconds))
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

fn in_a_batch<'a>(batch: &'a [&Touching], rates: &'a Rates) -> impl Iterator<Item = Task> + 'a {
    let most_points = batch.iter().map(|touching| touching.contacts.len()).max().unwrap_or_default();
    let how = if batch.len() == BATCH { Arithmetic::FourAtOnce { most_points } } else { Arithmetic::Alone };
    batch.iter().map(move |Touching { key, bodies, sides, contacts, patch, surface, .. }| {
        let patch = patch.patch(how != Arithmetic::Alone);
        Task::Contact(*key, Constraint::new(*bodies, *sides, contacts, patch, *surface, rates, how), patch.clone())
    })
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
