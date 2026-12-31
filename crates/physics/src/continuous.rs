use std::collections::{BTreeMap, BTreeSet};

use crate::bounds::{around_hull, reach_of_box, reach_of_capsule};
use crate::constraint::Motion;
use crate::engine_sort::sort;
use crate::flight::{self, Flight, Impact};
use crate::four::Motions;
use crate::manifold::Contact;
use crate::math::{Quat, Transform, Vec3, vec3};
use crate::scene::{BodyId, Form, Key, MetInFlight, Scene, Shape, Touched};
use crate::trig::{cosine, sine};

const PENETRATION_PUSHES_BY: f32 = 10.0;
const NOT_TOWARD_EACH_OTHER: f32 = -1e-6;
const GOES_ON_BY: f32 = 0.15;
const LEAST_TIME_LEFT: f32 = 0.01;
const NO_LENGTH: f32 = 1e-20;

#[derive(Clone, Copy)]
struct Flyer {
    center: Flight,
    motion: Motion,
    group: usize,
    time_left: f32,
    is_free: bool,
    is_done: bool,
}

struct Meeting {
    key: Key,
    id: usize,
    group: usize,
    bodies: [Option<BodyId>; 2],
    share: f32,
    impact: Option<Impact>,
    looked_again: usize,
    is_first_hit: bool,
}

impl Flyer {
    fn stop_at(&mut self, share: f32) {
        if !self.is_free {
            return;
        }
        self.center.from = self.center.place_at(share);
        self.center.to = self.center.from;
        self.time_left = ((1.0 - share) * self.time_left).max(LEAST_TIME_LEFT);
    }

    fn fly_on(&mut self, seconds: f32) {
        if !self.is_free {
            return;
        }
        let Transform { position, rotation } = self.center.from;
        let turn = self.motion.spin * seconds;
        let angle = (turn.y * turn.y + turn.x * turn.x + turn.z * turn.z).sqrt();
        let axis = if angle <= NO_LENGTH { vec3(1.0, 0.0, 0.0) } else { turn * (1.0 / angle) };
        let (half_sine, half_cosine) = (sine(angle * 0.5), cosine(angle * 0.5));
        self.center.to = Transform {
            position: position + self.motion.velocity * seconds,
            rotation: turned_on(rotation, axis * half_sine, half_cosine),
        };
    }
}

/// The product of two rotations with its sums in another order than elsewhere in the engine, which decides the last bit.
fn turned_on(q: Quat, axis: Vec3, cosine: f32) -> Quat {
    Quat {
        x: (cosine * q.x + q.w * axis.x + q.y * axis.z) - q.z * axis.y,
        y: (q.w * axis.y + q.y * cosine + q.z * axis.x) - axis.z * q.x,
        z: (q.w * axis.z + q.z * cosine + axis.y * q.x) - q.y * axis.x,
        w: ((q.w * cosine - q.x * axis.x) - q.y * axis.y) - q.z * axis.z,
    }
}

fn center_and_half_of_the_bounds(form: &Form, place: &Transform) -> [Vec3; 2] {
    match form {
        Form::Sphere { radius } => [place.position, vec3(*radius, *radius, *radius)],
        Form::Capsule(capsule) => [place.position, reach_of_capsule(place, *capsule)],
        Form::Box { half } => [place.position, reach_of_box(place, *half)],
        Form::Hull(solid) => around_hull(place, solid).into(),
    }
}

fn way_along(impact: &Impact, [a, b]: [&Flight; 2]) -> f32 {
    let (way, normal) = (a.way() - b.way(), impact.normal);
    -normal.y * way.y + -normal.x * way.x + -normal.z * way.z
}

fn squared(v: Vec3) -> f32 {
    v.y * v.y + v.x * v.x + v.z * v.z
}

/// After a step the engine sweeps bodies with continuous collision along their way and stops them, and what they hit, at
/// the first impact. The game has one such body, the big stone of a factory.
impl Scene {
    pub(crate) fn stop_what_flies_through(&mut self, starts: &[Transform], motions: &Motions) -> Vec<(BodyId, Motion)> {
        if !self.is_anyone_fast(starts) {
            return vec![];
        }
        let mut meetings = self.meetings_of_the_continuous();
        let group_of = self.note_the_groups(&mut meetings);
        sort(&mut meetings, |a, b| a.group < b.group);
        let sizes: Vec<usize> = meetings.chunk_by(|a, b| a.group == b.group).map(<[Meeting]>::len).collect();
        let flyer = |(body, group): (&BodyId, &usize)| {
            let center = Flight { from: starts[*body], to: self.bodies[*body].center_to_world };
            let (motion, is_free) = (motions.of(*body), self.is_free(*body));
            (*body, Flyer { center, motion, group: *group, time_left: 1.0, is_free, is_done: false })
        };
        let mut flyers: BTreeMap<BodyId, Flyer> = group_of.iter().map(flyer).collect();
        for meeting in &mut meetings {
            meeting.share = self.estimated(meeting, &flyers);
        }
        self.fly_by_groups(&mut meetings, &mut flyers);
        let mut rest = &meetings[..];
        for size in sizes {
            let (own, others) = rest.split_at(size);
            rest = others;
            let in_time = own.iter().take_while(|meeting| meeting.share <= 1.0);
            in_time.filter(|meeting| meeting.is_first_hit).for_each(|meeting| self.note_the_hit(meeting));
        }
        let mut changed = Vec::new();
        for (body, flyer) in flyers.into_iter().filter(|(_, flyer)| flyer.is_done && flyer.is_free) {
            self.bodies[body].center_to_world = flyer.center.to;
            self.body_was_placed(body);
            changed.push((body, flyer.motion));
        }
        changed
    }

    /// The engine starts each group at the pair where the one before it ended and never looks whose pair that is. A held
    /// body is a group of its own without pairs, so it takes the first pair of the next group away from it.
    fn fly_by_groups(&self, meetings: &mut [Meeting], flyers: &mut BTreeMap<BodyId, Flyer>) {
        let is_static = |meeting: &Meeting| meeting.bodies.contains(&None);
        let groups = flyers.values().map(|flyer| flyer.group + 1).max().unwrap_or_default();
        let mut start = 0;
        for group in 0..groups {
            if start >= meetings.len() {
                break;
            }
            let end = start + 1 + meetings[start + 1..].iter().take_while(|meeting| meeting.group == group).count();
            let own = &mut meetings[start..end];
            sort(own, |a, b| a.share < b.share || (a.share <= b.share && !is_static(a) && is_static(b)));
            self.go_through(own, flyers, group);
            start = end;
        }
    }

    fn is_free(&self, body: BodyId) -> bool {
        !self.bodies[body].is_kinematic
    }

    fn note_the_groups(&self, meetings: &mut [Meeting]) -> BTreeMap<BodyId, usize> {
        let mut known: Vec<(BodyId, usize)> = Vec::new();
        for body in meetings.iter().flat_map(|meeting| meeting.bodies).flatten() {
            if known.iter().all(|(own, _)| *own != body) {
                known.push((body, known.len()));
            }
        }
        let free = |meeting: &Meeting| meeting.bodies.map(|body| body.filter(|body| self.is_free(*body)));
        for meeting in meetings.iter() {
            let [Some(a), Some(b)] = free(meeting) else { continue };
            let of = |body: BodyId| known.iter().find(|(own, _)| *own == body).map(|(_, group)| *group);
            let (Some(a), Some(b)) = (of(a), of(b)) else { continue };
            known.iter_mut().filter(|(_, group)| *group == a.max(b)).for_each(|(_, group)| *group = a.min(b));
        }
        let firsts: BTreeSet<usize> = known.iter().map(|(_, group)| *group).collect();
        let places: BTreeMap<usize, usize> = firsts.into_iter().zip(0..).collect();
        let group_of: BTreeMap<BodyId, usize> = known.into_iter().map(|(body, group)| (body, places[&group])).collect();
        for meeting in meetings {
            let groups = free(meeting).into_iter().flatten().map(|body| group_of[&body]);
            meeting.group = groups.min().unwrap_or(usize::MAX);
        }
        group_of
    }

    fn is_anyone_fast(&self, starts: &[Transform]) -> bool {
        let is_fast = |body: &BodyId| {
            let center = Flight { from: starts[*body], to: self.bodies[*body].center_to_world };
            self.shapes_of(*body).iter().map(|shape| &self.shapes[*shape]).any(|shape| {
                let least = flight::least_way(&shape.form);
                squared(self.flight_of(shape, center).way()) - least * least >= 0.0
            })
        };
        let moves = |body: &&BodyId| !self.bodies[**body].sleep.asleep && self.is_free(**body);
        self.reach.continuous.iter().filter(moves).any(is_fast)
    }

    fn meetings_of_the_continuous(&self) -> Vec<Meeting> {
        let bodies = |key: &Key| [key.0, key.1].map(|shape| self.shapes[shape].body);
        let is_met = |key: &Key| bodies(key).iter().flatten().any(|body| self.reach.continuous.contains(body));
        let mut met: Vec<Meeting> = self
            .pairs
            .iter()
            .filter(|(key, _)| is_met(key))
            .filter_map(|(key, pair)| {
                let (share, impact, looked_again, is_first_hit) = (f32::MAX, None, 0, false);
                Some(Meeting {
                    key: *key,
                    id: pair.id?,
                    group: 0,
                    bodies: bodies(key),
                    share,
                    impact,
                    looked_again,
                    is_first_hit,
                })
            })
            .collect();
        met.sort_by_key(|meeting| meeting.id);
        met
    }

    fn flight_of(&self, shape: &Shape, center: Flight) -> Flight {
        let to_shape = |body: BodyId, center: Transform| {
            center.child(&self.bodies[body].center_in_body.inverse()).child(&shape.place)
        };
        match shape.body {
            Some(body) => Flight { from: to_shape(body, center.from), to: to_shape(body, center.to) },
            None => Flight { from: shape.place, to: shape.place },
        }
    }

    fn flights_of(&self, meeting: &Meeting, flyers: &BTreeMap<BodyId, Flyer>) -> [Flight; 2] {
        [meeting.key.0, meeting.key.1].map(|shape| {
            let shape = &self.shapes[shape];
            let still = Flight { from: shape.place, to: shape.place };
            self.flight_of(shape, shape.body.map_or(still, |body| flyers[&body].center))
        })
    }

    fn forms_of(&self, meeting: &Meeting) -> [&Form; 2] {
        [&self.shapes[meeting.key.0].form, &self.shapes[meeting.key.1].form]
    }

    fn estimated(&self, meeting: &Meeting, flyers: &BTreeMap<BodyId, Flyer>) -> f32 {
        let (forms, [a, b]) = (self.forms_of(meeting), self.flights_of(meeting, flyers));
        let least = flight::least_way(forms[1]) + flight::least_way(forms[0]);
        if squared(a.way() - b.way()) <= least * least {
            return f32::MAX;
        }
        let bounds = [center_and_half_of_the_bounds(forms[0], &a.to), center_and_half_of_the_bounds(forms[1], &b.to)];
        flight::estimate([a.way(), b.way()], bounds).unwrap_or(f32::MAX)
    }

    fn swept(&self, meeting: &Meeting, flyers: &BTreeMap<BodyId, Flyer>) -> Option<Impact> {
        let (forms, [a, b]) = (self.forms_of(meeting), self.flights_of(meeting, flyers));
        let impact = flight::impact(forms, [&a, &b]).filter(|impact| impact.share < 1.0)?;
        let along = way_along(&impact, [&a, &b]);
        (flight::least_way(forms[1]) + flight::least_way(forms[0]) <= along).then_some(impact)
    }

    fn go_through(&self, meetings: &mut [Meeting], flyers: &mut BTreeMap<BodyId, Flyer>, group: usize) {
        let mut seconds = self.settings.step_seconds;
        let mut looks = 1;
        let mut at = 0;
        while at < meetings.len() && meetings[at].share <= 1.0 {
            let bodies = meetings[at].bodies;
            let is_open = |body: Option<BodyId>| body.is_some_and(|body| !flyers[&body].is_done);
            if !bodies.into_iter().any(is_open) {
                at += 1;
                continue;
            }
            if meetings[at].impact.is_none() {
                meetings[at].impact = self.swept(&meetings[at], flyers);
                meetings[at].share = meetings[at].impact.map_or(f32::MAX, |impact| impact.share);
                let earlier = meetings[at + 1..].iter().take_while(|next| next.share < meetings[at].share).count();
                if earlier > 0 {
                    meetings[at..=at + earlier].rotate_left(1);
                    continue;
                }
            }
            let Some(impact) = meetings[at].impact else { break };
            meetings[at].is_first_hit = bodies.into_iter().flatten().all(|body| !flyers[&body].is_done);
            self.push_apart(&meetings[at], &impact, flyers, seconds);
            let share = impact.share.max(0.0);
            meetings[at].share = share;
            if share > 0.0 {
                for flyer in flyers.values_mut().filter(|own| own.group == group && own.is_free && !own.is_done) {
                    flyer.center.from = flyer.center.place_at(share);
                    flyer.time_left = ((1.0 - share) * flyer.time_left).max(LEAST_TIME_LEFT);
                }
                seconds -= share * seconds;
                let one_over = 1.0 / (1.0 - share);
                for later in &mut meetings[at + 1..] {
                    later.share = (later.share - share) * one_over;
                    if let Some(impact) = &mut later.impact {
                        impact.share = later.share;
                    }
                }
            }
            self.look_again(meetings, at, looks, flyers);
            looks += 1;
            at += 1;
        }
    }

    /// Only pairs of two bodies are looked at again, because the engine sweeps against still things just once.
    fn look_again(&self, meetings: &mut [Meeting], hit: usize, looks: usize, flyers: &BTreeMap<BodyId, Flyer>) {
        let [a, b] = meetings[hit].bodies;
        let mut at = hit + 1;
        while at < meetings.len() {
            let [one, other] = meetings[at].bodies;
            let shares_one = (one == a && other != b)
                || (other == a && one != b)
                || (one == b && other != a)
                || (other == b && one != a);
            let is_changed = one.is_some() && other.is_some() && shares_one;
            if !is_changed || std::mem::replace(&mut meetings[at].looked_again, looks) == looks {
                at += 1;
                continue;
            }
            let before = meetings[at].share;
            let now = self.estimated(&meetings[at], flyers);
            (meetings[at].share, meetings[at].impact) = (now, None);
            if now < before {
                let later = meetings[hit + 1..at].iter().rev().take_while(|own| own.share > now).count();
                meetings[at - later..=at].rotate_right(1);
            } else if now > before {
                let earlier = meetings[at + 1..].iter().take_while(|own| own.share < now).count();
                meetings[at..=at + earlier].rotate_left(1);
                if earlier > 0 {
                    continue;
                }
            }
            at += 1;
        }
    }

    fn push_apart(&self, meeting: &Meeting, impact: &Impact, flyers: &mut BTreeMap<BodyId, Flyer>, seconds: f32) {
        let [a, b] = meeting.bodies;
        let shapes = [meeting.key.0, meeting.key.1].map(|shape| &self.shapes[shape]);
        let mass = |body: Option<BodyId>| {
            body.filter(|body| self.is_free(*body)).map_or(0.0, |body| self.bodies[body].inverse_mass)
        };
        let [mass_a, mass_b] = [mass(a), mass(b)];
        let speed = |body: Option<BodyId>, shape: &Shape| {
            let Some(Motion { velocity, spin }) = body.map(|body| flyers[&body].motion) else { return Vec3::ZERO };
            let arm = shape.place.position;
            let turning =
                vec3(spin.y * arm.z - spin.z * arm.y, spin.z * arm.x - spin.x * arm.z, spin.x * arm.y - spin.y * arm.x);
            turning + velocity
        };
        let normal = -impact.normal;
        let apart = speed(b, shapes[1]) - speed(a, shapes[0]);
        let depth = (-impact.share).max(0.0);
        let toward = apart.x * normal.x + apart.y * normal.y + apart.z * normal.z + depth * -PENETRATION_PUSHES_BY;
        let is_open = [a, b].into_iter().flatten().all(|body| !flyers[&body].is_done);
        let mut goes_on = self.goes_on_after(meeting, impact, flyers);
        if toward < NOT_TOWARD_EACH_OTHER {
            let bounce = shapes[0].surface.with(shapes[1].surface).bounce;
            let impulse = (bounce + 1.0) * toward * (1.0 / (mass_b + mass_a));
            if impulse < 0.0 && is_open {
                for (body, by) in [(a, mass_a), (b, -mass_b)] {
                    if let Some(flyer) = body.and_then(|body| flyers.get_mut(&body)) {
                        flyer.motion.velocity = normal * impulse * by + flyer.motion.velocity;
                    }
                }
            } else if impulse < 0.0 {
                goes_on = 0.0;
            }
        }
        for body in [a, b].into_iter().flatten() {
            let Some(flyer) = flyers.get_mut(&body).filter(|flyer| !flyer.is_done) else { continue };
            flyer.stop_at(impact.share.max(0.0));
            if goes_on > 0.0 {
                flyer.fly_on(seconds);
                flyer.stop_at(goes_on);
            }
            flyer.is_done = true;
        }
    }

    /// What overlaps already goes on for a small part of the way, so that it does not stay stuck.
    fn goes_on_after(&self, meeting: &Meeting, impact: &Impact, flyers: &BTreeMap<BodyId, Flyer>) -> f32 {
        let is_fresh = meeting.bodies.into_iter().flatten().all(|body| flyers[&body].time_left >= 1.0);
        if impact.share > 0.0 || !is_fresh {
            return 0.0;
        }
        let (forms, [a, b]) = (self.forms_of(meeting), self.flights_of(meeting, flyers));
        let other = meeting.bodies[1].map_or(f32::MAX, |_| flight::least_way(forms[1]));
        flight::least_way(forms[0]).min(other) * GOES_ON_BY / way_along(impact, [&a, &b])
    }

    fn note_the_hit(&mut self, meeting: &Meeting) {
        let Some((impact, pair)) = meeting.impact.zip(self.pairs.get_mut(&meeting.key)) else { return };
        if !pair.contacts.is_empty() {
            return;
        }
        pair.has_met_before = true;
        self.met_in_flight.push(MetInFlight { key: meeting.key, born: pair.born, bodies: meeting.bodies });
        self.lasting_from_the_next_step(meeting.key);
        let contact = Contact { point: impact.point, normal: impact.normal, separation: 0.0 };
        self.touched.push(Touched { shapes: meeting.key, contacts: vec![contact], is_new: true });
    }
}
