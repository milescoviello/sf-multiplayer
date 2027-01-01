use std::collections::VecDeque;

use crate::joint::{Freedom, Joint};
use crate::math::{Transform, vec3};
use crate::rounds::Bodies;
use crate::sse;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hinge {
    pub bodies: Bodies,
    pub movable: Bodies,
    pub is_pulled: bool,
}

#[derive(Clone, Copy, Debug)]
struct Branch {
    body: usize,
    joint: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Chains {
    hinges: Vec<Hinge>,
    pulled: Vec<Branch>,
}

const PULLED_TO_AN_ANCHOR: u32 = 1 << 31;
const ANCHORED: u32 = 1 << 30;

/// Which part of a chain stays where it is and which ones are pulled along depends on the order in which joints joined
/// the bodies into a group.
fn groups(hinges: &[Hinge], bodies: usize) -> Vec<Vec<usize>> {
    let mut root_of: Vec<usize> = (0..bodies).collect();
    let mut heights = vec![0u32; bodies];
    let mut members: Vec<Vec<usize>> = vec![vec![]; bodies];
    for hinge in hinges {
        for body in hinge.bodies.into_iter().flatten() {
            if root_of[body] == body && members[body].is_empty() {
                members[body].push(body);
            }
        }
        let [Some(one), Some(other)] = hinge.bodies.map(|body| Some(root_of[body?])) else { continue };
        if one == other {
            continue;
        }
        let (kept, gone) = if heights[one] > heights[other] { (one, other) } else { (other, one) };
        if kept == other {
            heights[other] += 1;
        }
        let joined = std::mem::take(&mut members[gone]);
        for body in &joined {
            root_of[*body] = kept;
        }
        members[kept].extend(joined);
    }
    members.retain(|group| !group.is_empty());
    members
}

fn branches(hinges: &[Hinge], bodies: usize) -> Vec<Branch> {
    let mut held_by = vec![Vec::new(); bodies];
    for (index, hinge) in hinges.iter().enumerate() {
        for body in hinge.movable.iter().flatten() {
            held_by[*body].push(index);
        }
    }
    let other = |joint: usize, body: usize| hinges[joint].movable.into_iter().flatten().find(|other| *other != body);
    let anchor = |body: usize| held_by[body].iter().copied().find(|joint| other(*joint, body).is_none());
    let rank = |body: usize| {
        let to_bodies = held_by[body].iter().filter(|joint| other(**joint, body).is_some()).count() as u32;
        to_bodies
            + anchor(body).map_or(0, |joint| {
                let is_pulled = hinges[joint].is_pulled;
                ANCHORED + if is_pulled { PULLED_TO_AN_ANCHOR } else { 0 }
            })
    };
    let mut found: Vec<Branch> = Vec::new();
    let mut is_known = vec![false; bodies];
    for group in groups(hinges, bodies) {
        let movable = group.into_iter().filter(|body| !held_by[*body].is_empty());
        let mut ranked: Vec<(u32, usize)> = movable.map(|body| (rank(body), body)).collect();
        sort(&mut ranked, |one, other| one.0 > other.0);
        let mut waiting: VecDeque<usize> = VecDeque::new();
        for (_, body) in ranked.iter().filter(|(rank, _)| rank & PULLED_TO_AN_ANCHOR != 0) {
            is_known[*body] = true;
            waiting.push_back(*body);
            found.extend(anchor(*body).map(|joint| Branch { body: *body, joint }));
        }
        for root in ranked.into_iter().map(|(_, body)| Some(body)).chain([None]) {
            while let Some(body) = waiting.pop_front() {
                for joint in &held_by[body] {
                    let Some(next) = other(*joint, body).filter(|next| !is_known[*next]) else { continue };
                    is_known[next] = true;
                    found.push(Branch { body: next, joint: *joint });
                    waiting.push_back(next);
                }
            }
            if let Some(root) = root.filter(|body| !is_known[*body]) {
                is_known[root] = true;
                waiting.push_back(root);
            }
        }
    }
    found
}

/// The engine's own quick sort leaves equal elements in another order than a stable sort would.
fn sort<T: Copy>(all: &mut [T], is_first: impl Fn(&T, &T) -> bool + Copy) {
    const SMALL: usize = 5;
    if all.len() <= SMALL {
        for start in 0..all.len().saturating_sub(1) {
            let mut best = start;
            for at in start + 1..all.len() {
                if is_first(&all[at], &all[best]) {
                    best = at;
                }
            }
            all.swap(best, start);
        }
        return;
    }
    let last = all.len() - 1;
    let middle = last / 2;
    for (later, earlier) in [(middle, 0), (last, 0), (last, middle)] {
        if is_first(&all[later], &all[earlier]) {
            all.swap(earlier, later);
        }
    }
    all.swap(middle, last - 1);
    let pivot = all[last - 1];
    let (mut low, mut high) = (0, last - 1);
    loop {
        low += 1;
        while is_first(&all[low], &pivot) {
            low += 1;
        }
        high -= 1;
        while is_first(&pivot, &all[high]) {
            high -= 1;
        }
        if low >= high {
            break;
        }
        all.swap(low, high);
    }
    all.swap(low, last - 1);
    let (before, after) = all.split_at_mut(low);
    sort(before, is_first);
    sort(&mut after[1..], is_first);
}

impl Chains {
    pub fn follow(&mut self, hinges: impl Iterator<Item = Hinge> + Clone, bodies: usize) {
        if hinges.clone().eq(self.hinges.iter().copied()) {
            return;
        }
        self.hinges = hinges.collect();
        self.pulled = branches(&self.hinges, bodies);
        self.pulled.retain(|branch| self.hinges[branch.joint].is_pulled);
    }

    pub fn project(
        &self,
        joints: &[Joint],
        frames_in_centers: &[[Transform; 2]],
        places: &mut [Transform],
        holds: impl Fn(usize) -> bool,
    ) {
        for Branch { body, joint } in self.pulled.iter().filter(|branch| holds(branch.joint)) {
            let (own, frames) = (&joints[*joint], &frames_in_centers[*joint]);
            let Some(farthest) = own.projection_distance else { continue };
            let at = own.bodies.map(|body| body.map_or(Transform::IDENTITY, |body| places[body]));
            let side = usize::from(self.hinges[*joint].movable[1] == Some(*body));
            if let Some(place) = pulled(own, frames, farthest, at, side) {
                places[*body] = place;
            }
        }
    }
}

fn pulled(
    joint: &Joint,
    [own_a, own_b]: &[Transform; 2],
    farthest: f32,
    bodies: [Transform; 2],
    side: usize,
) -> Option<Transform> {
    let (a, mut b) = (bodies[0].child(own_a), bodies[1].child(own_b));
    if sse::dot4(a.rotation, b.rotation) < 0.0 {
        b.rotation = b.rotation * -1.0;
    }
    let off = a.rotation.rotate_inverse(b.position - a.position);
    let kept = |axis: usize, part: f32| if joint.linear[axis] == Freedom::Locked { part } else { 0.0 };
    let stretched = vec3(kept(0, off.x), kept(1, off.y), kept(2, off.z));
    let squared = stretched.magnitude_squared();
    if squared <= farthest * farthest {
        return None;
    }
    let near = stretched * (1.0 / squared.sqrt()) * farthest;
    let wanted = Transform { position: near + (off - stretched), rotation: a.rotation.conjugate() * b.rotation };
    let place = if side == 1 {
        a.child(&wanted.child(&own_b.inverse()))
    } else {
        let (back, own) = (wanted.rotation.conjugate(), own_a.inverse());
        b.child(&Transform { position: back.rotate(own.position - wanted.position), rotation: back * own.rotation })
    };
    Some(Transform { rotation: place.rotation.normalized(), ..place })
}
