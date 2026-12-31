use std::cell::LazyCell;
use std::ops::Deref;

use crate::boxes::{self, contains};
use crate::epa;
use crate::gjk::{self, Block, Convex, Outcome, Support};
use crate::hull::{Hull, Solid, flattened};
use crate::manifold::{Contact, Manifold, Point};
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::sse::{self, Frame};

const KEEPS_A_POINT: f32 = 0.8;
const REPLACES_A_POINT: f32 = 0.05;
const CORE_MARGIN_SHARE: f32 = 0.15;
const LEAST_MARGIN_SHARE: f32 = 0.05;
const SAME_DIRECTION: f32 = 0.9999;
const MOST_DIRECTIONS: usize = 256;

struct Side<'a> {
    hull: &'a dyn Deref<Target = Hull>,
    core: &'a dyn Convex,
    whole: &'a dyn Convex,
    center: Vec3,
    margin: f32,
}

struct Moved<'a> {
    shape: &'a dyn Convex,
    frame: &'a Frame,
}

impl Convex for Moved<'_> {
    fn support(&self, direction: Vec3) -> Support {
        let found = self.shape.support(self.frame.rotate_inverse(direction));
        Support { point: self.frame.point(found.point), id: found.id }
    }

    fn corner(&self, id: usize) -> Vec3 {
        self.frame.point(self.shape.corner(id))
    }

    fn margin(&self) -> f32 {
        self.shape.margin()
    }

    fn least_margin(&self) -> f32 {
        self.shape.least_margin()
    }

    fn is_round(&self) -> bool {
        false
    }

    fn cut_off(&self, id: usize) -> f32 {
        self.shape.cut_off(id)
    }
}

pub(crate) struct Crate(pub(crate) Block);

impl Convex for Crate {
    fn support(&self, direction: Vec3) -> Support {
        self.0.support(direction)
    }

    fn corner(&self, id: usize) -> Vec3 {
        self.0.corner(id)
    }

    fn margin(&self) -> f32 {
        self.0.margin
    }

    fn least_margin(&self) -> f32 {
        self.0.least_margin
    }

    fn is_round(&self) -> bool {
        false
    }

    fn cut_off(&self, _: usize) -> f32 {
        let margin = self.0.margin;
        sse::length(vec3(margin, margin, margin)) - margin
    }
}

pub fn box_and_hull(
    manifold: &mut Manifold,
    half: Vec3,
    solid: &Solid,
    places: [&Transform; 2],
    reach: f32,
) -> Vec<Contact> {
    let least = sse::smallest(half);
    let (margin, least_margin) = (least * CORE_MARGIN_SHARE, least * LEAST_MARGIN_SHARE);
    let core = Crate(Block { core: half.map(|part| part - margin), margin, least_margin });
    let whole = boxes::whole(half);
    let hull = LazyCell::new(|| Hull::of_box(half));
    let own = Side { hull: &hull, core: &core, whole: &whole, center: Vec3::ZERO, margin: boxes::margin(half) };
    let (core, whole) = (solid.core(), solid.whole());
    let other = Side { hull: &&solid.hull, core: &core, whole: &whole, center: solid.center, margin: solid.margin() };
    contacts(manifold, Pair::BoxAndHull, [own, other], places, reach)
}

pub fn two_hulls(manifold: &mut Manifold, [a, b]: [&Solid; 2], places: [&Transform; 2], reach: f32) -> Vec<Contact> {
    let (core_a, core_b, whole_a, whole_b) = (a.core(), b.core(), a.whole(), b.whole());
    let own = Side { hull: &&a.hull, core: &core_a, whole: &whole_a, center: a.center, margin: a.margin() };
    let other = Side { hull: &&b.hull, core: &core_b, whole: &whole_b, center: b.center, margin: b.margin() };
    contacts(manifold, Pair::TwoHulls, [own, other], places, reach)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pair {
    BoxAndHull,
    TwoHulls,
}

fn contacts(
    manifold: &mut Manifold,
    pair: Pair,
    [a, b]: [Side; 2],
    places: [&Transform; 2],
    reach: f32,
) -> Vec<Contact> {
    let relative = sse::relative(places[1], places[0]);
    let to_b = Frame::of(&relative);
    let margin = a.margin.min(b.margin);
    let before = manifold.points.len();
    manifold.refresh(&to_b, margin * KEEPS_A_POINT);
    let left = manifold.points.len();
    if left == before && !manifold.is_outdated(&relative, margin) {
        return if before == 0 { vec![] } else { reported(manifold, manifold.normal(places[1]), places[1]) };
    }
    manifold.remember(relative);
    let core = Moved { shape: a.core, frame: &to_b };
    let found = match gjk::nearest(&core, b.core, to_b.position, reach, &mut manifold.warm, false) {
        Outcome::Apart => return vec![],
        Outcome::Unsure => None,
        Outcome::Touching(nearest) => Some((nearest, true)),
        Outcome::Overlapping => epa::deepest_of_whole(&Moved { shape: a.whole, frame: &to_b }, b.whole, &manifold.warm),
    };
    // Between two hulls the engine trusts the direction of a search that gave up, but not its point.
    let toward = found.filter(|(_, exact)| *exact || pair == Pair::TwoHulls).map(|(nearest, _)| nearest.normal);
    let nearest = found.filter(|(_, exact)| *exact).map(|(nearest, _)| Point {
        on_a: to_b.point_inverse(nearest.on_a),
        on_b: nearest.on_b,
        normal_in_b: nearest.normal,
        separation: nearest.depth,
    });
    if let Some(nearest) = nearest {
        manifold.add(nearest, margin * REPLACES_A_POINT);
        if left > 0 && manifold.points.len() >= before {
            let normal = match pair {
                Pair::BoxAndHull => sse::rotate(places[1].rotation, nearest.normal_in_b),
                Pair::TwoHulls => manifold.normal(places[1]),
            };
            return reported(manifold, normal, places[1]);
        }
    }
    let hulls: [&Hull; 2] = [a.hull, b.hull];
    let to_own = [Frame::of(&sse::relative(places[0], places[1])), to_b];
    let mut found = vec![];
    if let Some(normal) = toward {
        let faces = [hulls[0].face_against(to_own[1].rotate_inverse(normal)), hulls[1].face_against(-normal)];
        found =
            FacePair { reference: 1, faces, normal_in_b: hulls[1].normal(faces[1]) }.contacts(hulls, &to_own, reach);
    }
    if toward.is_none() || found.is_empty() && pair == Pair::TwoHulls {
        found = by_least_overlap(&[a, b], hulls, &to_own, reach);
    }
    if found.is_empty() {
        found.extend(nearest);
    }
    if found.is_empty() {
        return vec![];
    }
    manifold.replace(&found);
    reported(manifold, manifold.normal(places[1]), places[1])
}

fn reported(manifold: &Manifold, normal: Vec3, b: &Transform) -> Vec<Contact> {
    let contact = |found: &Point| Contact { point: sse::point(b, found.on_b), normal, separation: found.separation };
    manifold.points.iter().map(contact).collect()
}

struct FacePair {
    reference: usize,
    faces: [usize; 2],
    normal_in_b: Vec3,
}

impl FacePair {
    fn contacts(&self, hulls: [&Hull; 2], to_own: &[Frame; 2], reach: f32) -> Vec<Point> {
        let (own, other) = (self.reference, 1 - self.reference);
        let faces = [self.faces[own], self.faces[other]];
        let found = clipped([hulls[own], hulls[other]], faces, &to_own[other], reach);
        let normal_in_b = self.normal_in_b;
        let point = |(on_other, on_own, separation): (Vec3, Vec3, f32)| {
            let [on_a, on_b] = if own == 1 { [on_other, on_own] } else { [on_own, on_other] };
            Point { on_a, on_b, normal_in_b, separation }
        };
        found.into_iter().map(point).collect()
    }
}

struct Overlap {
    depth: f32,
    own: usize,
    face: usize,
    normal: Vec3,
}

/// When the faces that overlap least have no contact, the engine tries once more with the directions across two edges.
fn by_least_overlap(sides: &[Side; 2], hulls: [&Hull; 2], to_own: &[Frame; 2], reach: f32) -> Vec<Point> {
    let Some(Overlap { depth, own, face, normal }) = least_overlap(hulls, to_own, reach) else { return vec![] };
    let against = hulls[1 - own].face_against(to_own[1 - own].rotate(normal));
    let (faces, normal_in_b) =
        if own == 0 { ([face, against], -to_own[1].rotate(normal)) } else { ([against, face], hulls[1].normal(face)) };
    let found = FacePair { reference: own, faces, normal_in_b }.contacts(hulls, to_own, reach);
    if !found.is_empty() {
        return found;
    }
    let Some(normal) = least_overlap_across_edges(sides, hulls, to_own, reach, depth) else { return found };
    let faces = [hulls[0].face_against(-normal), hulls[1].face_against(to_own[1].rotate(normal))];
    FacePair { reference: 1, faces, normal_in_b: hulls[1].normal(faces[1]) }.contacts(hulls, to_own, reach)
}

fn overlap_along([(low, high), (other_low, other_high)]: [(f32, f32); 2], shift: f32, reach: f32) -> Option<f32> {
    let (other_low, other_high) = (shift + other_low, shift + other_high);
    (other_low <= high + reach && low <= other_high + reach).then_some(high - other_low)
}

fn least_overlap(hulls: [&Hull; 2], to_own: &[Frame; 2], reach: f32) -> Option<Overlap> {
    let mut best = Overlap { depth: f32::MAX, own: 0, face: 0, normal: Vec3::ZERO };
    for own in 0..2 {
        let (hull, other) = (hulls[own], hulls[1 - own]);
        for face in 0..hull.faces.len() {
            let (normal, low, high) = hull.reach_along(face);
            let there = other.reach(to_own[1 - own].rotate(normal));
            let depth = overlap_along([(low, high), there], sse::dot(to_own[own].position, normal), reach)?;
            if best.depth > depth {
                best = Overlap { depth, own, face, normal };
            }
        }
    }
    Some(best)
}

fn least_overlap_across_edges(
    [a, b]: &[Side; 2],
    hulls: [&Hull; 2],
    to_own: &[Frame; 2],
    reach: f32,
    mut least: f32,
) -> Option<Vec3> {
    let toward_b = to_own[0].point(b.center) - a.center;
    let toward_a = to_own[1].rotate(-toward_b);
    let nearest = [a.whole.support(toward_b).point, b.whole.support(toward_a).point];
    let edges = edges_beyond(hulls[0], to_own[0].point(nearest[1]), toward_b);
    let others = edges_beyond(hulls[1], to_own[1].point(nearest[0]), toward_a);
    let mut best = None;
    for (edge, other) in edges.iter().flat_map(|edge| others.iter().map(move |other| (edge, other))) {
        let across = edge.cross(to_own[0].rotate(*other));
        let squared = sse::dot(across, across);
        if f32::EPSILON > squared {
            continue;
        }
        let normal = across * (1.0 / squared.sqrt());
        let reached = [hulls[0].reach(normal), hulls[1].reach(to_own[1].rotate(normal))];
        let depth = overlap_along(reached, sse::dot(normal, to_own[0].position), reach)?;
        if least > depth {
            (least, best) = (depth, Some(normal));
        }
    }
    best
}

fn edges_beyond(hull: &Hull, point: Vec3, toward: Vec3) -> Vec<Vec3> {
    let toward = sse::normalized(toward);
    let beyond = |corner: Vec3| sse::dot(corner - point, toward) > 0.0;
    let mut found: Vec<Vec3> = Vec::new();
    for face in 0..hull.faces.len() {
        let corners = hull.outline(face);
        for (at, corner) in corners.iter().enumerate() {
            let before = corners[(at + corners.len() - 1) % corners.len()];
            if !beyond(before) && !beyond(*corner) {
                continue;
            }
            let edge = before - *corner;
            let direction = edge * (1.0 / edge.magnitude());
            let is_new = found.iter().all(|known| sse::dot(direction, *known).abs() <= SAME_DIRECTION);
            if is_new && found.len() < MOST_DIRECTIONS {
                found.push(direction);
            }
        }
    }
    found
}

type Clipped = (Vec3, Vec3, f32);

fn clipped([own, other]: [&Hull; 2], [face, incident]: [usize; 2], to_other: &Frame, reach: f32) -> Vec<Clipped> {
    let normal = own.normal(face);
    let flat = Mat33 { columns: flattened(normal) };
    let outline: Vec<Vec3> = own.outline(face).into_iter().map(|corner| sse::times(&flat, corner)).collect();
    let corners = other.outline(incident);
    let level = outline[0].z;
    let turned: Vec<Vec3> = corners.iter().map(|corner| sse::times(&flat, to_other.point_inverse(*corner))).collect();
    let heights: Vec<f32> = turned.iter().map(|corner| corner.z - level).collect();
    let deep: Vec<bool> = turned.iter().map(|corner| level + reach > corner.z).collect();
    let shadow: Vec<Vec3> = turned.iter().map(|corner| vec3(corner.x, corner.y, level)).collect();
    let mut found: Vec<Clipped> = vec![];
    let (low, high) = around(&outline);
    for index in (0..corners.len()).filter(|index| deep[*index]) {
        if contains(&outline, shadow[index], low, high) {
            found.push((corners[index], sse::transpose_times(&flat, shadow[index]), heights[index]));
        }
    }
    if found.len() == corners.len() {
        return found;
    }
    let (low, high) = around(&shadow);
    let steep = other.normal(incident);
    let along = to_other.rotate(normal);
    let mut inside = 0;
    for corner in outline.iter().filter(|corner| contains(&shadow, **corner, low, high)) {
        let on_own = sse::transpose_times(&flat, *corner);
        let there = to_other.point(on_own);
        let height = sse::dot(steep, corners[0] - there) / sse::dot(steep, along);
        if height > reach {
            continue;
        }
        inside += 1;
        found.push((along * height + there, on_own, height));
    }
    if inside == outline.len() {
        return found;
    }
    let mut end = corners.len() - 1;
    for start in 0..corners.len() {
        if deep[start] || deep[end] {
            let edge = [start, end]
                .map(|index| (shadow[index], vec3(shadow[index].x, shadow[index].y, heights[index] + level)));
            crossings(edge, &outline, level, reach, |on_other, on_own, height| {
                let there = to_other.point(sse::transpose_times(&flat, on_other));
                found.push((there, sse::transpose_times(&flat, on_own), height));
            });
        }
        end = start;
    }
    found
}

fn around(corners: &[Vec3]) -> (Vec3, Vec3) {
    let most = vec3(f32::MAX, f32::MAX, f32::MAX);
    let slack = vec3(f32::EPSILON, f32::EPSILON, 0.0);
    let (low, high) = (corners.iter().copied().fold(most, sse::min), corners.iter().copied().fold(-most, sse::max));
    (low - slack, high + slack)
}

fn crossings(
    [(from, high_from), (to, high_to)]: [(Vec3, Vec3); 2],
    outline: &[Vec3],
    level: f32,
    reach: f32,
    mut found: impl FnMut(Vec3, Vec3, f32),
) {
    let area = |a: Vec3, b: Vec3, c: Vec3| {
        let (ca, cb) = (a - c, b - c);
        ca.x * cb.y - ca.y * cb.x
    };
    let (low, high) = (sse::min(from, to), sse::max(from, to));
    let mut end = outline.len() - 1;
    for start in 0..outline.len() {
        let (one, other) = (outline[start], outline[end]);
        end = start;
        let (own_low, own_high) = (sse::min(one, other), sse::max(one, other));
        if low.x > own_high.x || low.y > own_high.y || own_low.x > high.x || own_low.y > high.y {
            continue;
        }
        let (a1, a2) = (area(one, other, from), area(one, other, to));
        if a1 * a2 >= 0.0 || area(from, to, one) * area(from, to, other) >= 0.0 {
            continue;
        }
        let share = a1 / (a2 - a1);
        let on_other = high_from - (high_to - high_from) * share;
        let height = on_other.z - level;
        if height <= reach {
            found(on_other, vec3(on_other.x, on_other.y, level), height);
        }
    }
}
