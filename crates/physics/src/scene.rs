use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::body::Body;
use crate::bounds::Bounds;
use crate::boxes;
use crate::capsule::{self, Capsule};
use crate::constraint::{Arithmetic, Constraint, Motion, Mover, Rates};
use crate::friction::{self, Patch, Surface};
use crate::groups::{Groups, Ids};
use crate::joint::Joint;
use crate::manifold::{Contact, Manifold};
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::round;
use crate::rounds::{Bodies, in_rounds};
use crate::rows::Rows;
use crate::sleep::Moving;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Sphere { radius: f32 },
    Capsule(Capsule),
    Box { half: Vec3 },
}

impl Form {
    fn rank(self) -> u8 {
        match self {
            Self::Sphere { .. } => 0,
            Self::Capsule(_) => 1,
            Self::Box { .. } => 2,
        }
    }

    fn bounds(self, place: &Transform, contact_offset: f32) -> Bounds {
        match self {
            Self::Sphere { radius } => Bounds::of_sphere(place.position, radius, contact_offset),
            Self::Capsule(capsule) => Bounds::of_capsule(place, capsule, contact_offset),
            Self::Box { half } => Bounds::of_box(place, half, contact_offset),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub body: Option<BodyId>,
    pub place: Transform,
    pub form: Form,
    pub surface: Surface,
}

#[derive(Clone, Default)]
struct Pair {
    id: usize,
    touching_since: u64,
    manifold: Manifold,
    patch: Option<Patch>,
    contacts: Vec<Contact>,
}

#[derive(Clone)]
pub struct Scene {
    pub settings: Settings,
    pub bodies: Vec<Body>,
    pub shapes: Vec<Shape>,
    pub joints: Vec<Joint>,
    pairs: BTreeMap<(usize, usize), Pair>,
    pair_ids: Ids,
    groups: Groups,
    grouped_joints: usize,
    steps: u64,
}

struct Touching<'a> {
    key: (usize, usize),
    id: usize,
    since: u64,
    bodies: Bodies,
    sides: [&'a Mover; 2],
    contacts: &'a [Contact],
    patch: &'a Patch,
    surface: Surface,
}

enum Task {
    Contact((usize, usize), Constraint),
    Joint(Rows),
}

impl Task {
    fn bodies(&self) -> Bodies {
        match self {
            Self::Contact(_, constraint) => constraint.bodies,
            Self::Joint(rows) => rows.bodies,
        }
    }

    fn solve(&mut self, a: &mut Motion, b: &mut Motion, with_friction: bool) {
        match self {
            Self::Contact(_, constraint) => constraint.solve(a, b, with_friction),
            Self::Joint(rows) => rows.solve(a, b),
        }
    }

    fn drop_bias(&mut self) {
        match self {
            Self::Contact(_, constraint) => constraint.drop_bias(),
            Self::Joint(rows) => rows.drop_bias(),
        }
    }
}

const BATCH: usize = 4;
const LENGTH_SCALE: f32 = 1.0;
const FRICTION_ITERATIONS: u8 = 3;

impl Scene {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            bodies: vec![],
            shapes: vec![],
            joints: vec![],
            pairs: BTreeMap::new(),
            pair_ids: Ids::default(),
            groups: Groups::default(),
            grouped_joints: 0,
            steps: 0,
        }
    }

    pub fn add(&mut self, body: Body) -> BodyId {
        self.bodies.push(body);
        self.groups.add_body();
        self.bodies.len() - 1
    }

    pub fn contacts(&self) -> impl Iterator<Item = ((usize, usize), &Contact)> {
        self.pairs.iter().flat_map(|(shapes, pair)| pair.contacts.iter().map(|contact| (*shapes, contact)))
    }

    pub fn step(&mut self) {
        self.steps += 1;
        self.place_held_bodies_again();
        self.find_contacts();
        let Settings { gravity, step_seconds, .. } = self.settings;
        let awake: BTreeSet<usize> = (0..self.bodies.len())
            .filter(|body| !self.bodies[*body].sleep.is_due())
            .map(|body| self.groups.of(body))
            .collect();
        let resting: Vec<bool> = (0..self.bodies.len()).map(|body| !awake.contains(&self.groups.of(body))).collect();
        for (body, resting) in self.bodies.iter_mut().zip(resting) {
            body.sleep.asleep = resting;
            if resting {
                (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
            } else {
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
            if body.sleep.asleep {
                continue;
            }
            let held = body.center_to_world.position;
            body.advance(motion.velocity, motion.spin, step_seconds);
            let moving = Moving {
                velocity: motion.velocity,
                spin: motion.spin,
                inverse_mass: body.inverse_mass,
                inverse_inertia: body.inverse_inertia,
                neighbours,
            };
            body.sleep.count_down(&moving, &body.center_to_world, self.settings.sleep_threshold, step_seconds);
            body.hold_at(held);
        }
        for _ in 0..velocity_iterations {
            solve_all(&mut constraints, &mut motions, true);
        }
        for task in constraints {
            let Task::Contact(key, constraint) = task else { continue };
            if let Some(patch) = self.pairs.get_mut(&key).and_then(|pair| pair.patch.as_mut()) {
                patch.broken = constraint.broken;
            }
        }
        for (body, motion) in self.bodies.iter_mut().zip(motions) {
            if !body.sleep.asleep {
                (body.velocity, body.spin) = (body.locks.moving(motion.velocity), motion.spin);
            }
        }
    }

    /// The engine forgets the contacts of a body that was moved from outside, even by nothing.
    fn place_held_bodies_again(&mut self) {
        let is_held = |body: &Body| body.locks.hold_a_place() && !body.sleep.asleep;
        for body in self.bodies.iter_mut().filter(|body| is_held(body)) {
            body.place_again();
        }
        for (key, pair) in &mut self.pairs {
            let bodies = [key.0, key.1].into_iter().filter_map(|shape| self.shapes[shape].body);
            if bodies.map(|body| &self.bodies[body]).any(is_held) {
                (pair.manifold, pair.patch) = (Manifold::default(), None);
            }
        }
    }

    fn neighbours(&self) -> Vec<u32> {
        let mut count = vec![0; self.bodies.len()];
        for (first, second) in self.pairs.keys() {
            for body in [first, second].into_iter().filter_map(|shape| self.shapes[*shape].body) {
                count[body] += 1;
            }
        }
        for body in self.joints.iter().flat_map(|joint| joint.bodies).flatten() {
            count[body] += 1;
        }
        count
    }

    fn pose_of(&self, shape: &Shape) -> Transform {
        shape.body.map_or(shape.place, |body| self.bodies[body].pose().child(&shape.place))
    }

    fn find_contacts(&mut self) {
        let offset = self.settings.contact_offset;
        let poses: Vec<Transform> = self.shapes.iter().map(|shape| self.pose_of(shape)).collect();
        let bounds: Vec<Bounds> =
            self.shapes.iter().zip(&poses).map(|(shape, pose)| shape.form.bounds(pose, offset)).collect();
        let near = self.near(&bounds);
        let mut parted = self.leave(&near);
        let mut near: Vec<(usize, usize)> = near.into_iter().collect();
        near.sort_by_key(newest_first);
        for key in near {
            self.pairs.entry(key).or_insert_with(|| Pair { id: self.pair_ids.take(), ..Pair::default() });
        }
        let mut met = Vec::new();
        for (key, pair) in &mut self.pairs {
            let (one, other) = (&self.shapes[key.0], &self.shapes[key.1]);
            let touched = !pair.contacts.is_empty();
            let places = [&poses[key.0], &poses[key.1]];
            pair.contacts = between(pair, [one.form, other.form], places, offset + offset);
            let touches = !pair.contacts.is_empty();
            if touches && !touched {
                pair.touching_since = self.steps;
            }
            if let ([Some(a), Some(b)], true) = ([one.body, other.body], touches != touched) {
                if touches { &mut met } else { &mut parted }.push((pair.id, [a, b]));
            }
        }
        self.regroup(met, parted);
    }

    fn near(&self, bounds: &[Bounds]) -> BTreeSet<(usize, usize)> {
        let mut found = BTreeSet::new();
        for (first, one) in self.shapes.iter().enumerate().filter(|(_, shape)| shape.body.is_some()) {
            for (second, other) in self.shapes.iter().enumerate() {
                let ordered = other.body.is_none() || first < second;
                if ordered
                    && one.body != other.body
                    && bounds[first].overlaps(&bounds[second])
                    && !self.jointed(one, other)
                {
                    found.insert((first, second));
                }
            }
        }
        found
    }

    fn jointed(&self, one: &Shape, other: &Shape) -> bool {
        let is_between = |bodies: Bodies| bodies == [one.body, other.body] || bodies == [other.body, one.body];
        other.body.is_some() && self.joints.iter().any(|joint| is_between(joint.bodies))
    }

    fn leave(&mut self, near: &BTreeSet<(usize, usize)>) -> Vec<(usize, [usize; 2])> {
        let mut parted = Vec::new();
        let mut left: Vec<(usize, usize)> = self.pairs.keys().filter(|key| !near.contains(key)).copied().collect();
        left.sort_by_key(newest_first);
        for key in left {
            let Some(pair) = self.pairs.remove(&key) else { continue };
            self.pair_ids.give_back(pair.id);
            match [key.0, key.1].map(|shape| self.shapes[shape].body) {
                [Some(a), Some(b)] if !pair.contacts.is_empty() => parted.push((pair.id, [a, b])),
                [Some(body), None] => self.bodies[body].sleep.disturb(),
                _ => {}
            }
        }
        parted
    }

    fn regroup(&mut self, mut met: Vec<(usize, [usize; 2])>, mut parted: Vec<(usize, [usize; 2])>) {
        let both = |bodies: Bodies| if let [Some(a), Some(b)] = bodies { Some([a, b]) } else { None };
        for joint in &self.joints[self.grouped_joints..] {
            if let Some(bodies) = both(joint.bodies) {
                self.groups.join(bodies);
            }
        }
        self.grouped_joints = self.joints.len();
        met.sort_unstable();
        parted.sort_unstable_by_key(|(id, _)| Reverse(*id));
        for (_, bodies) in met {
            self.groups.join(bodies);
        }
        if parted.is_empty() {
            return;
        }
        let touching = self.pairs.iter().filter(|(_, pair)| !pair.contacts.is_empty());
        let touching = touching.map(|(key, _)| [key.0, key.1].map(|shape| self.shapes[shape].body));
        let links: Vec<[usize; 2]> =
            touching.chain(self.joints.iter().map(|joint| joint.bodies)).filter_map(both).collect();
        for (_, bodies) in parted {
            self.groups.split(bodies, &links);
        }
    }

    fn constraints(&mut self, movers: &[Mover]) -> Vec<Task> {
        let Settings { step_seconds, bounce_threshold, .. } = self.settings;
        let rates = Rates { per_second: 1.0 / step_seconds, bounce_threshold: -bounce_threshold };
        let ground = Mover {
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            inverse_mass: 0.0,
            inverse_inertia: Mat33 { columns: [Vec3::ZERO; 3] },
            center: Transform::IDENTITY,
        };
        let mut found = Vec::new();
        for (key, pair) in &mut self.pairs {
            if pair.contacts.is_empty() {
                pair.patch = None;
                continue;
            }
            let shapes = [&self.shapes[key.0], &self.shapes[key.1]];
            let bodies = shapes.map(|shape| shape.body);
            if bodies.iter().flatten().all(|body| self.bodies[*body].sleep.asleep) {
                continue;
            }
            let sides = bodies.map(|body| body.map_or(&ground, |body| &movers[body]));
            let centers = [&sides[0].center, &sides[1].center];
            let patch = friction::matched(pair.patch.as_ref(), &pair.contacts, centers);
            let surface = shapes[0].surface.with(shapes[1].surface);
            let patch = pair.patch.insert(patch);
            found.push(Touching {
                key: *key,
                id: pair.id,
                since: pair.touching_since,
                bodies,
                sides,
                contacts: &pair.contacts,
                patch,
                surface,
            });
        }

        let group = |bodies: &Bodies| bodies.iter().flatten().next().map(|body| Reverse(self.groups.of(*body)));
        found.sort_by_key(|touching| (group(&touching.bodies), Reverse(touching.since), touching.id));
        let asleep = |bodies: &Bodies| bodies.iter().flatten().all(|body| self.bodies[*body].sleep.asleep);
        let mut joints: Vec<&Joint> = self.joints.iter().rev().filter(|joint| !asleep(&joint.bodies)).collect();
        joints.sort_by_key(|joint| group(&joint.bodies));
        let bodies: Vec<Bodies> =
            joints.iter().map(|joint| joint.bodies).chain(found.iter().map(|contact| contact.bodies)).collect();
        let mut ordered = Vec::with_capacity(bodies.len());
        for round in in_rounds(&bodies, self.bodies.len()) {
            for alike in round.chunk_by(|one, other| (*one < joints.len()) == (*other < joints.len())) {
                for batch in alike.chunks(BATCH) {
                    if batch[0] < joints.len() {
                        ordered.extend(batch.iter().map(|index| {
                            let joint = joints[*index];
                            let sides = joint.bodies.map(|body| body.map_or(&ground, |body| &movers[body]));
                            Task::Joint(joint.rows(sides, step_seconds))
                        }));
                        continue;
                    }
                    let batch = || batch.iter().map(|index| &found[*index - joints.len()]);
                    let most_points = batch().map(|touching| touching.contacts.len()).max().unwrap_or_default();
                    let how =
                        if batch().len() == BATCH { Arithmetic::FourAtOnce { most_points } } else { Arithmetic::Alone };
                    for Touching { key, bodies, sides, contacts, patch, surface, .. } in batch() {
                        let made = Constraint::new(*bodies, *sides, contacts, patch, *surface, &rates, how);
                        ordered.push(Task::Contact(*key, made));
                    }
                }
            }
        }
        ordered
    }
}

fn newest_first(key: &(usize, usize)) -> Reverse<(usize, usize)> {
    Reverse((key.0.max(key.1), key.0.min(key.1)))
}

fn between(pair: &mut Pair, [a, b]: [Form; 2], [place_a, place_b]: [&Transform; 2], reach: f32) -> Vec<Contact> {
    if a.rank() > b.rank() {
        let found = between(pair, [b, a], [place_b, place_a], reach);
        return found.into_iter().map(|contact| Contact { normal: -contact.normal, ..contact }).collect();
    }
    match (a, b) {
        (Form::Box { half: half_a }, Form::Box { half: half_b }) => {
            boxes::contacts(&mut pair.manifold, [half_a, half_b], [place_a, place_b], reach, LENGTH_SCALE)
        }
        (Form::Sphere { radius }, Form::Box { half }) => {
            round::sphere_and_box(place_a.position, radius, place_b, half, reach).into_iter().collect()
        }
        (Form::Sphere { radius: a }, Form::Sphere { radius: b }) => {
            round::two_spheres([place_a.position, place_b.position], [a, b], reach).into_iter().collect()
        }
        (Form::Sphere { radius }, Form::Capsule(capsule)) => {
            capsule::sphere_and_capsule(place_a.position, radius, capsule, place_b, reach).into_iter().collect()
        }
        (Form::Capsule(a), Form::Capsule(b)) => capsule::two_capsules([a, b], [place_a, place_b], reach),
        (Form::Capsule(capsule), Form::Box { half }) => {
            capsule::capsule_and_box(&mut pair.manifold, capsule, half, [place_a, place_b], reach, LENGTH_SCALE)
        }
        (Form::Box { .. }, Form::Sphere { .. } | Form::Capsule(_)) | (Form::Capsule(_), Form::Sphere { .. }) => {
            unreachable!("sorted by rank")
        }
    }
}

fn mover(body: &Body) -> Mover {
    Mover {
        velocity: body.velocity,
        spin: body.spin,
        inverse_mass: body.inverse_mass,
        inverse_inertia: body.world_inverse_inertia(),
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
