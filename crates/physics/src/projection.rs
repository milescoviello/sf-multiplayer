use std::cmp::Reverse;
use std::collections::VecDeque;

use crate::joint::{Freedom, Joint};
use crate::math::{Transform, vec3};
use crate::sse;

#[derive(Clone, Copy)]
pub struct Link<'a> {
    pub joint: &'a Joint,
    pub sides: [Option<usize>; 2],
    pub frames_in_centers: [Transform; 2],
}

struct Branch {
    body: usize,
    joint: usize,
}

fn branches(links: &[Link], bodies: usize) -> Vec<Branch> {
    let mut held_by = vec![Vec::new(); bodies];
    for (index, link) in links.iter().enumerate() {
        for body in link.sides.iter().flatten() {
            held_by[*body].push(index);
        }
    }
    let other = |joint: usize, body: usize| links[joint].sides.into_iter().flatten().find(|other| *other != body);
    let anchor = |body: usize| held_by[body].iter().copied().find(|joint| other(*joint, body).is_none());
    let pulls = |joint: &usize| links[*joint].joint.projection_distance.is_some();
    let mut found: Vec<Branch> =
        (0..bodies).filter_map(|body| anchor(body).filter(pulls).map(|joint| Branch { body, joint })).collect();
    let mut is_known = vec![false; bodies];
    for branch in &found {
        is_known[branch.body] = true;
    }
    let mut roots: Vec<usize> = (0..bodies).filter(|body| !held_by[*body].is_empty()).collect();
    roots.sort_by_key(|body| Reverse((anchor(*body).is_some(), held_by[*body].len())));
    let mut waiting: VecDeque<usize> = found.iter().map(|branch| branch.body).collect();
    for root in roots.into_iter().map(Some).chain([None]) {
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
    found
}

pub fn project(links: &[Link], places: &mut [Transform]) {
    for Branch { body, joint } in branches(links, places.len()) {
        let Link { joint, sides, frames_in_centers } = links[joint];
        let Some(farthest) = joint.projection_distance else { continue };
        let at = joint.bodies.map(|body| body.map_or(Transform::IDENTITY, |body| places[body]));
        let side = usize::from(sides[1] == Some(body));
        if let Some(place) = pulled(joint, &frames_in_centers, farthest, at, side) {
            places[body] = place;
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
    let (off, rotation) = (a.rotation.rotate_inverse(b.position - a.position), a.rotation.conjugate() * b.rotation);
    let kept = |axis: usize, part: f32| if joint.linear[axis] == Freedom::Locked { part } else { 0.0 };
    let stretched = vec3(kept(0, off.x), kept(1, off.y), kept(2, off.z));
    let squared = stretched.magnitude_squared();
    if squared <= farthest * farthest {
        return None;
    }
    let near = stretched * (1.0 / squared.sqrt()) * farthest;
    let wanted = Transform { position: near + (off - stretched), rotation };
    let place = if side == 1 {
        a.child(&wanted.child(&own_b.inverse()))
    } else {
        let (back, own) = (wanted.rotation.conjugate(), own_a.inverse());
        b.child(&Transform { position: back.rotate(own.position - wanted.position), rotation: back * own.rotation })
    };
    Some(Transform { rotation: place.rotation.normalized(), ..place })
}
