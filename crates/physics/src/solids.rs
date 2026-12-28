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

struct Side<'a> {
    hull: &'a dyn Deref<Target = Hull>,
    core: &'a dyn Convex,
    whole: &'a dyn Convex,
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

struct Crate(Block);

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
    length_scale: f32,
) -> Vec<Contact> {
    let least = sse::smallest(half);
    let (margin, least_margin) = (least * CORE_MARGIN_SHARE, least * LEAST_MARGIN_SHARE);
    let core = Crate(Block { core: half.map(|part| part - margin), margin, least_margin });
    let whole = Block { core: half, margin: 0.0, least_margin };
    let hull = LazyCell::new(|| Hull::of_box(half));
    let own = Side { hull: &hull, core: &core, whole: &whole, margin: boxes::margin(half, length_scale) };
    let (core, whole) = (solid.core(), solid.whole());
    let other = Side { hull: &&solid.hull, core: &core, whole: &whole, margin: solid.margin(length_scale) };
    contacts(manifold, Pair::BoxAndHull, [own, other], places, reach)
}

pub fn two_hulls(
    manifold: &mut Manifold,
    [a, b]: [&Solid; 2],
    places: [&Transform; 2],
    reach: f32,
    length_scale: f32,
) -> Vec<Contact> {
    let (core_a, core_b, whole_a, whole_b) = (a.core(), b.core(), a.whole(), b.whole());
    let own = Side { hull: &&a.hull, core: &core_a, whole: &whole_a, margin: a.margin(length_scale) };
    let other = Side { hull: &&b.hull, core: &core_b, whole: &whole_b, margin: b.margin(length_scale) };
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
    let nearest = match gjk::nearest(&core, b.core, to_b.position, reach, &mut manifold.warm, false) {
        Outcome::Apart => return vec![],
        Outcome::Unsure => None,
        Outcome::Touching(nearest) => Some(nearest),
        Outcome::Overlapping => epa::deepest(&Moved { shape: a.whole, frame: &to_b }, b.whole, &manifold.warm)
            .and_then(|(nearest, exact)| exact.then_some(nearest)),
    };
    let nearest = nearest.map(|nearest| Point {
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
    if let Some(Point { normal_in_b: normal, .. }) = nearest {
        let faces = [hulls[0].face_against(to_own[1].rotate_inverse(normal)), hulls[1].face_against(-normal)];
        found = Faces { reference: 1, faces }.contacts(hulls, &to_own, reach);
    }
    if nearest.is_none() || found.is_empty() && pair == Pair::TwoHulls {
        found = least_overlap(hulls, &to_own, reach).map_or(vec![], |faces| faces.contacts(hulls, &to_own, reach));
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

struct Faces {
    reference: usize,
    faces: [usize; 2],
}

impl Faces {
    fn contacts(&self, hulls: [&Hull; 2], to_own: &[Frame; 2], reach: f32) -> Vec<Point> {
        let (own, other) = (self.reference, 1 - self.reference);
        let faces = [self.faces[own], self.faces[other]];
        let found = clipped([hulls[own], hulls[other]], faces, &to_own[other], reach);
        let normal = hulls[own].normal(self.faces[own]);
        let normal_in_b = if own == 1 { normal } else { -to_own[1].rotate(normal) };
        let point = |(on_other, on_own, separation): (Vec3, Vec3, f32)| {
            let [on_a, on_b] = if own == 1 { [on_other, on_own] } else { [on_own, on_other] };
            Point { on_a, on_b, normal_in_b, separation }
        };
        found.into_iter().map(point).collect()
    }
}

fn least_overlap(hulls: [&Hull; 2], to_own: &[Frame; 2], reach: f32) -> Option<Faces> {
    let mut best = (f32::MAX, 0, 0, Vec3::ZERO);
    for own in 0..2 {
        let (hull, other) = (hulls[own], hulls[1 - own]);
        let (from_other, to_other) = (&to_own[own], &to_own[1 - own]);
        for face in 0..hull.faces.len() {
            let (normal, low, high) = hull.reach_along(face);
            let shift = sse::dot(from_other.position, normal);
            let (other_low, other_high) = other.reach(to_other.rotate(normal));
            let (other_low, other_high) = (shift + other_low, shift + other_high);
            if other_low > high + reach || low > other_high + reach {
                return None;
            }
            if best.0 > high - other_low {
                best = (high - other_low, own, face, normal);
            }
        }
    }
    let (_, own, face, normal) = best;
    let against = hulls[1 - own].face_against(to_own[1 - own].rotate(normal));
    let faces = if own == 0 { [face, against] } else { [against, face] };
    Some(Faces { reference: own, faces })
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
    (corners.iter().copied().fold(most, sse::min), corners.iter().copied().fold(-most, sse::max))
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
