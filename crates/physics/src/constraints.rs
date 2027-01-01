use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ops::Range;

use crate::body::Body;
use crate::constraint::{Arithmetic, Constraint, FourConstraints, Mover, Rates};
use crate::four::{AT_ONCE, Motions, Places};
use crate::friction::{self, Held, Patch};
use crate::joint::Joint;
use crate::math::{Mat33, Transform, Vec3};
use crate::merge::{Point, merged};
use crate::rounds::{Bodies, Rounds};
use crate::rows::{Drawn, Masses};
use crate::scene::{BodyId, Key, Pair, Scene};
use crate::solver::{FourJoints, Solver, Touch};

const MOST_IN_ONE: usize = 64;
const UNMOVED: Mat33 = Mat33 { columns: [Vec3::ZERO; 3] };
const GROUND: Mover = Mover {
    velocity: Vec3::ZERO,
    spin: Vec3::ZERO,
    inverse_mass: 0.0,
    inverse_inertia: UNMOVED,
    center: Transform::IDENTITY,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Workspace {
    pub(crate) solver: Solver,
    pub(crate) frames_in_centers: Vec<[Transform; 2]>,
    pub(crate) motions: Motions,
    rounds: Rounds,
    batch: Lanes,
    leftovers: Lanes,
    tasks: Vec<Task>,
    own: Vec<Task>,
    bodies: Vec<Bodies>,
}

#[derive(Clone, Debug, Default)]
struct Lanes {
    joints: Vec<(usize, Bodies)>,
    drawn: [Drawn; AT_ONCE],
}

#[derive(Clone, Copy)]
struct Found<'a> {
    key: Key,
    pair: &'a Pair,
    owners: Bodies,
}

struct Touching<'a> {
    found: Range<usize>,
    points: Vec<Point>,
    patches: &'a [Patch],
    owners: Bodies,
    bodies: Bodies,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    Free((Reverse<(bool, usize)>, usize)),
    Held(Reverse<usize>),
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Joint,
    Contact,
}

#[derive(Clone, Copy, Debug)]
struct Task {
    kind: Kind,
    index: usize,
    bodies: Bodies,
    group: Option<usize>,
}

struct Maker<'a> {
    scene: &'a Scene,
    movers: &'a [Mover],
    found: &'a [Found<'a>],
    touching: &'a [Touching<'a>],
    frames_in_centers: &'a [[Transform; 2]],
    solver: &'a mut Solver,
    batch: &'a mut Lanes,
    leftovers: &'a mut Lanes,
}

pub(crate) fn mover(body: &Body) -> Mover {
    Mover {
        velocity: body.velocity,
        spin: body.spin,
        inverse_mass: if body.is_kinematic { 0.0 } else { body.inverse_mass },
        inverse_inertia: if body.is_kinematic { UNMOVED } else { body.world_inverse_inertia() },
        center: body.center_to_world,
    }
}

fn sides<'a>(movers: &'a [Mover], bodies: &Bodies) -> [&'a Mover; 2] {
    bodies.map(|body| body.map_or(&GROUND, |body| &movers[body]))
}

impl Lanes {
    fn draw(&mut self, scene: &Scene, (joint, bodies): (usize, Bodies), frames: &[Transform; 2], movers: &[Mover]) {
        let own = &scene.joints[joint];
        own.draw(sides(movers, &own.bodies), frames, &mut self.drawn[self.joints.len()]);
        self.joints.push((joint, bodies));
    }

    /// The engine calculates four joints at once only when all of them have something to solve.
    fn are_all_solvable(&self) -> bool {
        self.joints.len() == AT_ONCE && !self.drawn.iter().any(Drawn::is_empty)
    }

    fn take_from(&mut self, other: &mut Self, place: usize) {
        if !other.drawn[place].is_empty() {
            std::mem::swap(&mut other.drawn[place], &mut self.drawn[self.joints.len()]);
            self.joints.push(other.joints[place]);
        }
    }

    fn hand_over(&mut self, scene: &Scene, movers: &[Mover], solver: &mut Solver, is_batch: bool) {
        if self.joints.is_empty() {
            return;
        }
        for drawn in &mut self.drawn[self.joints.len()..] {
            drawn.clear();
        }
        let at = |place: usize| self.joints.get(place).copied();
        let four = [at(0), at(1), at(2), at(3)];
        let bodies = four.map(|joint| joint.map_or([None; 2], |(_, bodies)| bodies));
        let movers =
            four.map(|joint| joint.map_or([&GROUND; 2], |(joint, _)| sides(movers, &scene.joints[joint].bodies)));
        let joints = FourJoints {
            joints: four.map(|joint| joint.map(|(joint, _)| joint)),
            places: Places::of(bodies, scene.bodies.len()),
            masses: Masses::of(movers.each_ref()),
            is_batch,
        };
        solver.add_joints(joints, &self.drawn, scene.settings.step_seconds);
        self.joints.clear();
    }
}

impl Maker<'_> {
    /// No two constraints of a round share a body, so joints that are solved alone can wait until there are four.
    fn make_a_round(&mut self, tasks: &[Task], round: &[usize]) {
        for alike in round.chunk_by(|one, other| tasks[*one].kind == tasks[*other].kind) {
            for batch in alike.chunks(AT_ONCE) {
                match tasks[batch[0]].kind {
                    Kind::Joint => self.make_joints(batch.iter().map(|index| &tasks[*index])),
                    Kind::Contact => self.make_contacts(batch.iter().map(|index| &tasks[*index])),
                }
            }
        }
        self.leftovers.hand_over(self.scene, self.movers, self.solver, false);
    }

    fn make_joints<'t>(&mut self, tasks: impl Iterator<Item = &'t Task>) {
        self.batch.joints.clear();
        for Task { index, bodies, .. } in tasks {
            self.batch.draw(self.scene, (*index, *bodies), &self.frames_in_centers[*index], self.movers);
        }
        if self.batch.are_all_solvable() {
            return self.batch.hand_over(self.scene, self.movers, self.solver, true);
        }
        for place in 0..self.batch.joints.len() {
            self.leftovers.take_from(self.batch, place);
            if self.leftovers.joints.len() == AT_ONCE {
                self.leftovers.hand_over(self.scene, self.movers, self.solver, false);
            }
        }
    }

    fn make_contacts<'t>(&mut self, tasks: impl Iterator<Item = &'t Task>) {
        let settings = &self.scene.settings;
        let rates = Rates { per_second: 1.0 / settings.step_seconds, bounce_threshold: -settings.bounce_threshold };
        let batch: Vec<&Touching> = tasks.map(|task| &self.touching[task.index]).collect();
        let is_whole = batch.len() == AT_ONCE;
        let held = batch.iter().map(|Touching { patches, points, owners, .. }| {
            let [a, b] = sides(self.movers, owners);
            friction::held(patches, points, [&a.center, &b.center], is_whole)
        });
        let held: Vec<Vec<Held>> = held.collect();
        let most_sides = held.iter().map(Vec::len).max().unwrap_or_default();
        let most = |side: usize| held.iter().filter_map(|held| held.get(side)).map(|held| held.points.len()).max();
        let most_points: Vec<usize> = (0..most_sides).filter_map(most).collect();
        let how = if is_whole { Arithmetic::FourAtOnce { most_points: &most_points } } else { Arithmetic::Alone };
        let mut constraints = Vec::with_capacity(AT_ONCE);
        let mut touches = Vec::with_capacity(AT_ONCE);
        for (Touching { found, owners, .. }, held) in batch.into_iter().zip(held) {
            constraints.push(Constraint::new(*owners, sides(self.movers, owners), &held, &rates, how));
            touches.push(Touch {
                keys: self.found[found.clone()].iter().map(|found| found.key).collect(),
                patches: held.into_iter().map(|held| held.patch).collect(),
            });
        }
        if let [a, b, c, d] = &constraints[..] {
            let places = Places::of([a.bodies, b.bodies, c.bodies, d.bodies], self.scene.bodies.len());
            return self.solver.add_four_contacts(FourConstraints::of([a, b, c, d]), places, touches);
        }
        for (constraint, touch) in constraints.into_iter().zip(touches) {
            self.solver.add_contact(constraint, touch);
        }
    }
}

impl Scene {
    fn frames_in_centers(&self, joint: &Joint) -> [Transform; 2] {
        std::array::from_fn(|side| {
            let frame = &joint.frames_in_body[side];
            joint.bodies[side].map_or(*frame, |body| self.bodies[body].center_in_body.within(frame))
        })
    }

    pub(crate) fn constraints(&mut self, movers: &[Mover]) -> Box<Workspace> {
        for pair in self.pairs.values_mut().filter(|pair| pair.contacts.is_empty()) {
            pair.patches.clear();
        }
        let mut workspace = self.workspace.take().unwrap_or_default();
        let found = self.found();
        let touching = self.touching(&found);
        let Workspace { solver, frames_in_centers, rounds, batch, leftovers, tasks, own, bodies, .. } = &mut *workspace;
        solver.clear();
        frames_in_centers.clear();
        frames_in_centers.extend(self.joints.iter().map(|joint| self.frames_in_centers(joint)));
        self.note_tasks(tasks, &touching);
        let mut constrained: Vec<usize> = tasks.iter().filter_map(|task| task.group).collect();
        let packs = self.groups.packed(&mut self.awake_groups(), &mut constrained);
        let scene = &*self;
        let mut maker =
            Maker { scene, movers, found: &found, touching: &touching, frames_in_centers, solver, batch, leftovers };
        for groups in packs {
            own.clear();
            own.extend(tasks.iter().filter(|task| task.group.is_some_and(|group| groups.contains(&group))));
            bodies.clear();
            bodies.extend(own.iter().map(|task| task.bodies));
            rounds.sort(bodies, self.bodies.len());
            for round in rounds.iter() {
                maker.make_a_round(own, round);
            }
        }
        workspace
    }

    fn note_tasks(&self, tasks: &mut Vec<Task>, touching: &[Touching]) {
        let task = |kind: Kind, index: usize, bodies: Bodies| {
            let [a, b] = bodies;
            Task { kind, index, bodies, group: a.or(b).and_then(|body| self.groups.of(body)) }
        };
        tasks.clear();
        for (index, joint) in self.joints.iter().enumerate().rev() {
            let bodies = self.movable_of(&joint.bodies);
            if !self.are_asleep(&bodies) {
                tasks.push(task(Kind::Joint, index, bodies));
            }
        }
        tasks.extend(touching.iter().enumerate().map(|(index, own)| task(Kind::Contact, index, own.bodies)));
    }

    fn awake_groups(&self) -> Vec<usize> {
        let awake = self.bodies.iter().enumerate().filter(|(_, body)| !body.sleep.asleep);
        awake.filter_map(|(id, _)| self.groups.of(id)).collect()
    }

    fn are_asleep(&self, bodies: &Bodies) -> bool {
        bodies.iter().flatten().all(|body| self.bodies[*body].sleep.asleep)
    }

    fn found(&self) -> Vec<Found<'_>> {
        let waits = |key: &Key| self.met_in_flight.iter().any(|own| own.key == *key);
        let touches = self.pairs.iter().filter(|(key, pair)| !pair.contacts.is_empty() && !waits(key));
        let mut found: Vec<Found> = touches
            .map(|(key, pair)| Found { key: *key, pair, owners: [key.0, key.1].map(|shape| self.shapes[shape].body) })
            .filter(|found| !self.are_asleep(&self.movable_of(&found.owners)))
            .collect();
        if found.len() < 2 {
            return found;
        }
        let turns = self.groups.turns();
        let is_held = |body: &BodyId| self.bodies[*body].is_kinematic;
        let are_some_held = found.iter().any(|found| found.owners.iter().flatten().any(is_held));
        let held_turns = if are_some_held { self.groups.turns_of_held_bodies() } else { BTreeMap::new() };
        let turn = |body: Option<BodyId>, key: &Key| match body {
            Some(body) if is_held(&body) => Turn::Held(Reverse(held_turns.get(key).copied().unwrap_or_default())),
            Some(body) => Turn::Free(turns[body]),
            None => Turn::Ground,
        };
        found.sort_by_cached_key(|Found { key, pair, owners: [first, second] }| {
            (turn(*second, key), turn(*first, key), pair.turn)
        });
        found
    }

    fn touching<'a>(&self, found: &[Found<'a>]) -> Vec<Touching<'a>> {
        let mut whole: Vec<Touching> = Vec::with_capacity(found.len());
        for (index, Found { key, pair, owners }) in found.iter().enumerate() {
            let surfaces = [key.0, key.1].map(|shape| self.shapes[shape].surface);
            let points = pair.contacts.iter().map(|contact| Point { contact: *contact, surfaces });
            let is_one_held = owners.iter().flatten().any(|body| self.bodies[*body].is_kinematic);
            let fits = |last: &&mut Touching| {
                !is_one_held && last.owners == *owners && last.points.len() + pair.contacts.len() <= MOST_IN_ONE
            };
            if let Some(last) = whole.last_mut().filter(fits) {
                last.found.end = index + 1;
                last.points.extend(points);
            } else {
                let bodies = self.movable_of(owners);
                let found = index..index + 1;
                whole.push(Touching {
                    found,
                    points: points.collect(),
                    patches: &pair.patches,
                    owners: *owners,
                    bodies,
                });
            }
        }
        for touching in whole.iter_mut().filter(|touching| touching.found.len() > 1) {
            touching.points = merged(&touching.points);
        }
        whole
    }
}
