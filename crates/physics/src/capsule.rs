use std::cell::LazyCell;
use std::ops::Deref;

use crate::boxes::{self, contains};
use crate::epa;
use crate::gjk::{self, Block, Convex, Nearest, Outcome, Support};
use crate::hull::{Hull, Solid, flattened};
use crate::manifold::{Contact, Manifold, Point};
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::sse::{self, Frame};

const KEEPS_A_POINT: f32 = 0.8;
const REPLACES_A_POINT: f32 = 0.1;
const KEEPS_A_POINT_ON_A_HULL: f32 = 1.25;
const REPLACES_A_POINT_ON_A_HULL: f32 = 0.05;
const KEEPS_A_BALL: f32 = 0.05;
const OWN_MARGIN_SHARE: f32 = 0.05;
const PAST_AN_EDGE: f32 = 0.005;
const PARALLEL: f32 = 0.9998;
const SAME_PLACE: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub radius: f32,
    pub half_height: f32,
}

pub(crate) struct Segment {
    ends: [Vec3; 2],
    radius: f32,
    is_round: bool,
}

impl Segment {
    /// What counts as round keeps its radius out of the depth, and the engine wants it in there when something flies.
    pub(crate) fn in_flight(Capsule { radius, half_height }: Capsule) -> Self {
        Self { ends: [half_height, -half_height].map(|end| vec3(end, 0.0, 0.0)), radius, is_round: false }
    }
}

impl Convex for Segment {
    fn support(&self, direction: Vec3) -> Support {
        let id = usize::from(sse::dot(self.ends[0], direction) > sse::dot(self.ends[1], direction));
        Support { point: self.corner(id), id }
    }

    fn corner(&self, id: usize) -> Vec3 {
        self.ends[1 - id]
    }

    fn margin(&self) -> f32 {
        self.radius
    }

    fn least_margin(&self) -> f32 {
        self.radius
    }

    fn is_round(&self) -> bool {
        self.is_round
    }
}

struct Other<'a, C: Convex> {
    shape: &'a C,
    hull: &'a dyn Deref<Target = Hull>,
    middle: Vec3,
    margin: f32,
    is_box: bool,
}

pub fn capsule_and_box(
    manifold: &mut Manifold,
    capsule: Capsule,
    half: Vec3,
    places: [&Transform; 2],
    reach: f32,
) -> Vec<Contact> {
    let shape = Block { core: half, margin: 0.0, least_margin: sse::smallest(half) * 0.05 };
    let margin = boxes::margin(half).min(capsule.radius);
    let hull = LazyCell::new(|| Hull::of_box(half));
    let other = Other { shape: &shape, hull: &hull, middle: places[1].position, margin, is_box: true };
    capsule_and(manifold, capsule, &other, places, reach)
}

pub fn capsule_and_hull(
    manifold: &mut Manifold,
    capsule: Capsule,
    solid: &Solid,
    places: [&Transform; 2],
    reach: f32,
) -> Vec<Contact> {
    let margin = solid.margin().min(capsule.radius * OWN_MARGIN_SHARE);
    let other = Other { shape: &solid.whole(), hull: &&solid.hull, middle: Vec3::ZERO, margin, is_box: false };
    capsule_and(manifold, capsule, &other, places, reach)
}

fn capsule_and(
    manifold: &mut Manifold,
    capsule: Capsule,
    other: &Other<impl Convex>,
    [a, b]: [&Transform; 2],
    reach: f32,
) -> Vec<Contact> {
    let relative = sse::relative(b, a);
    let to_b = Frame::of(&relative);
    let (keeps, replaces) = if other.is_box {
        (KEEPS_A_POINT, REPLACES_A_POINT)
    } else {
        (KEEPS_A_POINT_ON_A_HULL, REPLACES_A_POINT_ON_A_HULL)
    };
    let before = manifold.points.len();
    manifold.refresh(&to_b, other.margin * keeps);
    let lost = manifold.points.len() != before;
    if !lost && !manifold.is_outdated_segment(&relative, other.margin) {
        return if before == 0 { vec![] } else { reported(manifold, manifold.normal(b), a, capsule.radius) };
    }
    manifold.remember(relative);
    let tip = to_b.rotate(vec3(capsule.half_height, 0.0, 0.0));
    let segment = Segment { ends: [to_b.position + tip, to_b.position - tip], radius: capsule.radius, is_round: true };
    let toward = to_b.position - other.middle;
    let nearest = match gjk::nearest(&segment, other.shape, toward, reach, &mut manifold.warm, true) {
        Outcome::Apart => return vec![],
        Outcome::Unsure => None,
        Outcome::Touching(nearest) => Some(nearest),
        Outcome::Overlapping => {
            epa::deepest(&segment, other.shape, &manifold.warm).and_then(|(nearest, exact)| exact.then_some(nearest))
        }
    };
    let point = |nearest: &Nearest, on_a: Vec3| Point {
        on_a,
        on_b: nearest.on_b,
        normal_in_b: nearest.normal,
        separation: nearest.depth,
    };
    if let (Some(nearest), false) = (&nearest, before == 0 || lost) {
        let on_a = if other.is_box {
            sse::rotate(relative.rotation.conjugate(), nearest.on_a - relative.position)
        } else {
            to_b.point_inverse(nearest.on_a)
        };
        manifold.add_to_two(point(nearest, on_a), other.margin * replaces);
        return reported(manifold, sse::rotate(b.rotation, nearest.normal), a, capsule.radius);
    }
    let Some(normal) = nearest.map_or_else(|| least_overlap(other.hull, &segment, reach), |it| Some(it.normal)) else {
        return vec![];
    };
    let mut found = along_the_side(other, &segment, &to_b, normal, reach);
    if found.is_empty() {
        found.extend(nearest.iter().map(|nearest| point(nearest, to_b.point_inverse(nearest.on_a))));
    }
    manifold.replace_two(&found);
    reported(manifold, sse::rotate(b.rotation, normal), a, capsule.radius)
}

fn reported(manifold: &Manifold, normal: Vec3, a: &Transform, radius: f32) -> Vec<Contact> {
    let contact = |point: &Point| Contact {
        point: sse::point(a, point.on_a) - normal * radius,
        normal,
        separation: point.separation - radius,
    };
    manifold.points.iter().map(contact).collect()
}

fn along_the_side(other: &Other<impl Convex>, segment: &Segment, to_b: &Frame, normal: Vec3, reach: f32) -> Vec<Point> {
    let hull: &Hull = other.hull;
    let mut found = vec![];
    let widened = segment.radius + reach;
    if other.is_box {
        let face = hull.face_against(-normal);
        ends_over_face(&hull.outline(face), hull.normal(face), segment, to_b, normal, widened, &mut found);
    } else {
        ends_through_planes(hull, segment, to_b, normal, widened, &mut found);
    }
    if found.len() < 2 {
        let corners = hull.outline(hull.face_against(-normal));
        let mut end = corners.len() - 1;
        for start in 0..corners.len() {
            found.extend(crossing(segment.ends, normal, [corners[start], corners[end]], to_b, widened));
            end = start;
        }
    }
    found
}

fn ends_through_planes(
    hull: &Hull,
    segment: &Segment,
    to_b: &Frame,
    normal: Vec3,
    widened: f32,
    found: &mut Vec<Point>,
) {
    for end in segment.ends {
        if let Some(depth) = hull.crossed_by(end, -normal).filter(|depth| widened >= *depth) {
            let on_b = -normal * depth + end;
            found.push(Point { on_a: to_b.point_inverse(end), on_b, normal_in_b: normal, separation: depth });
        }
    }
}

struct LeastOverlap<'a> {
    segment: &'a Segment,
    reach: f32,
    least: f32,
    axis: Vec3,
}

impl<'a> LeastOverlap<'a> {
    fn of_faces(hull: &Hull, segment: &'a Segment, reach: f32) -> Option<Self> {
        let mut found = Self { segment, reach, least: f32::MAX, axis: vec3(0.0, 1.0, 0.0) };
        (0..hull.faces.len()).all(|face| found.meets(hull.reach_along(face))).then_some(found)
    }

    fn meets(&mut self, (axis, low, high): (Vec3, f32, f32)) -> bool {
        let [one, other] = self.segment.ends.map(|end| sse::dot(end, axis));
        let (own_low, own_high) = (one.min(other) - self.segment.radius, one.max(other) + self.segment.radius);
        if own_low > high + self.reach || low > own_high + self.reach {
            return false;
        }
        if self.least > high - own_low {
            (self.least, self.axis) = (high - own_low, axis);
        }
        true
    }
}

fn least_overlap(hull: &Hull, segment: &Segment, reach: f32) -> Option<Vec3> {
    let mut found = LeastOverlap::of_faces(hull, segment, reach)?;
    let own = segment.ends[1] - segment.ends[0];
    for edge in (0..hull.faces.len()).flat_map(|face| hull.edges_of(face)) {
        let across = own.cross(edge);
        let squared = sse::dot(across, across);
        if f32::EPSILON > squared {
            continue;
        }
        let length = squared.sqrt();
        let axis = across.map(|part| part / length);
        let (low, high) = hull.reach(axis);
        if !found.meets((axis, low, high)) {
            return None;
        }
    }
    Some(found.axis)
}

fn ends_over_face(
    corners: &[Vec3],
    face_normal: Vec3,
    segment: &Segment,
    to_b: &Frame,
    normal: Vec3,
    widened: f32,
    found: &mut Vec<Point>,
) {
    let facing = sse::dot(face_normal, normal);
    let inverse = if facing > 0.0 { 1.0 / facing } else { 0.0 };
    let heights = segment.ends.map(|end| sse::dot(face_normal, end - corners[0]) * inverse);
    if heights.iter().all(|height| *height > widened) {
        return;
    }
    let flat = Mat33 { columns: flattened(face_normal) };
    let outline: Vec<Vec3> = corners.iter().map(|corner| sse::times(&flat, *corner)).collect();
    let low = outline.iter().copied().fold(Vec3::ZERO.map(|_| f32::MAX), sse::min);
    let high = outline.iter().copied().fold(Vec3::ZERO.map(|_| -f32::MAX), sse::max);
    for (end, height) in segment.ends.into_iter().zip(heights).filter(|(_, height)| widened >= *height) {
        let below = end - normal * height;
        if contains(&outline, sse::times(&flat, below), low, high) {
            found.push(Point { on_a: to_b.point_inverse(end), on_b: below, normal_in_b: normal, separation: height });
        }
    }
}

fn crossing([p, q]: [Vec3; 2], normal: Vec3, [a, b]: [Vec3; 2], to_b: &Frame, widened: f32) -> Option<Point> {
    let edge = b - a;
    let across = edge.cross(normal);
    let (at, of_p, of_q) = (sse::dot(across, a), sse::dot(across, p), sse::dot(across, q));
    if (of_p - at) * (of_q - at) > 0.0 {
        return None;
    }
    let own = q - p;
    let slope = sse::dot(across, own);
    if slope == 0.0 {
        return None;
    }
    let on_own = own * ((at - of_p) / slope) + p;
    let aside = normal.cross(own);
    let from_a = on_own - a;
    let share = sse::dot(aside, from_a) / sse::dot(aside, edge);
    if share > 1.0 + PAST_AN_EDGE || 0.0 - PAST_AN_EDGE > share {
        return None;
    }
    let away = from_a - edge * share;
    let height = sse::dot(away, normal);
    (widened >= height).then(|| Point {
        on_a: to_b.point_inverse(on_own),
        on_b: on_own - away,
        normal_in_b: normal,
        separation: height,
    })
}

pub fn sphere_and_hull(
    manifold: &mut Manifold,
    radius: f32,
    solid: &Solid,
    [a, b]: [&Transform; 2],
    reach: f32,
) -> Option<Contact> {
    let relative = sse::relative(b, a);
    let margin = solid.margin().min(radius);
    let before = manifold.points.len();
    manifold.refresh(&Frame::of(&relative), margin * KEEPS_A_BALL);
    let contact = |normal: Vec3, separation: f32| {
        let normal = sse::rotate(b.rotation, normal);
        Contact { point: a.position - normal * radius, normal, separation: separation - radius }
    };
    if manifold.points.len() == before && !manifold.is_outdated_segment(&relative, margin) {
        return manifold.points.first().map(|point| contact(point.normal_in_b, point.separation));
    }
    manifold.remember(relative);
    let center = relative.position;
    let segment = Segment { ends: [center; 2], radius, is_round: true };
    let shape = solid.whole();
    let nearest = match gjk::nearest(&segment, &shape, center, reach, &mut manifold.warm, true) {
        Outcome::Apart => return None,
        Outcome::Unsure => None,
        Outcome::Touching(nearest) => Some(nearest),
        Outcome::Overlapping => {
            epa::deepest(&segment, &shape, &manifold.warm).and_then(|(nearest, exact)| exact.then_some(nearest))
        }
    };
    let (on_b, normal, separation) = if let Some(nearest) = nearest {
        (nearest.on_b, nearest.normal, nearest.depth)
    } else {
        let normal = LeastOverlap::of_faces(&solid.hull, &segment, reach)?.axis;
        let enters = solid.hull.crossed_by(center, -normal).filter(|enters| radius + reach >= *enters)?;
        (center - normal * enters, normal, enters)
    };
    manifold.replace(&[Point { on_a: Vec3::ZERO, on_b, normal_in_b: normal, separation }]);
    Some(contact(normal, separation))
}

fn tip_of(place: &Transform, half_height: f32) -> Vec3 {
    let q = place.rotation;
    let (x2, w2) = (q.x * 2.0, q.w * 2.0);
    let axis = vec3(q.w, q.z, -q.y) * w2 + vec3(q.x, q.y, q.z) * x2;
    vec3(axis.x - 1.0, axis.y, axis.z) * half_height
}

pub fn sphere_and_capsule(
    center: Vec3,
    radius: f32,
    capsule: Capsule,
    place: &Transform,
    reach: f32,
) -> Option<Contact> {
    let tip = tip_of(place, capsule.half_height);
    let (start, end) = (place.position + tip, place.position - tip);
    let radii = radius + capsule.radius;
    let widened = radii + reach;
    let (away, along) = (center - start, end - start);
    let squared_length = sse::dot(along, along);
    let share = sse::dot(away, along) * (1.0 / squared_length);
    let share = share.clamp(0.0, 1.0);
    let share = if squared_length == 0.0 { 0.0 } else { share };
    let apart = away - along * share;
    let squared = sse::dot(apart, apart);
    if squared >= widened * widened {
        return None;
    }
    let nearest = (end - start) * share + start;
    let direction = center - nearest;
    let length = sse::length(direction);
    let normal = if length > 0.0 { direction * (1.0 / length) } else { vec3(1.0, 0.0, 0.0) };
    Some(Contact { point: center - normal * radius, normal, separation: squared.sqrt() - radii })
}

pub fn two_capsules([a, b]: [Capsule; 2], [place_a, place_b]: [&Transform; 2], reach: f32) -> Vec<Contact> {
    let middle = (place_a.position + place_b.position) * 0.5;
    let ends = |capsule: Capsule, place: &Transform| {
        let (center, tip) = (place.position - middle, tip_of(place, capsule.half_height));
        [center + tip, center - tip]
    };
    let ([s0, e0], [s1, e1]) = (ends(a, place_a), ends(b, place_b));
    let (d0, d1) = (e0 - s0, e1 - s1);
    let radii = a.radius + b.radius;
    let widened = (radii + reach) * (radii + reach);
    let (squared, t0, t1) = between_segments(s0, d0, s1, d1);
    if squared > widened {
        return vec![];
    }
    let contact = |on_axis: Vec3, normal: Vec3, distance: f32| Contact {
        point: (on_axis - normal * a.radius) + middle,
        normal,
        separation: distance - radii,
    };
    let direction = |d: Vec3| {
        let squared = sse::dot(d, d);
        let length = squared.sqrt();
        if SAME_PLACE > squared { Vec3::ZERO } else { d.map(|part| part / length) }
    };
    if sse::dot(direction(d0), direction(d1)).abs() > PARALLEL {
        let share = |start: Vec3, along: Vec3, point: Vec3| {
            let squared = sse::dot(along, along);
            if squared == 0.0 { 0.0 } else { sse::dot(point - start, along) / squared }
        };
        let onto_0 = [s1, e1].map(|point| (share(s0, d0, point), point));
        let onto_1 = [s0, e0].map(|point| (share(s1, d1, point), point));
        let sides = onto_0.map(|(t, point)| (t, d0 * t + s0, point)).into_iter();
        let sides = sides.chain(onto_1.map(|(t, point)| (t, point, d1 * t + s1)));
        let found: Vec<Contact> = sides
            .filter(|(t, _, _)| (0.0..=1.0).contains(t))
            .filter_map(|(_, on_a, on_b)| {
                let away = on_a - on_b;
                let squared = sse::dot(away, away);
                let distance = squared.sqrt();
                (squared > SAME_PLACE && widened > squared)
                    .then(|| contact(on_a, away.map(|part| part / distance), distance))
            })
            .collect();
        if !found.is_empty() {
            return found;
        }
    }
    let (on_a, on_b) = (d0 * t0 + s0, d1 * t1 + s1);
    let meets = SAME_PLACE > squared;
    let fallback = if sse::dot(d0, d0) > SAME_PLACE { d0 } else { vec3(1.0, 0.0, 0.0) };
    let normal = sse::normalized(if meets { fallback } else { on_a - on_b });
    vec![contact(on_a, normal, if meets { 0.0 } else { squared.sqrt() })]
}

fn between_segments(p1: Vec3, d1: Vec3, p2: Vec3, d2: Vec3) -> (f32, f32, f32) {
    let r = p1 - p2;
    let (a, e, b, c) = (sse::dot(d1, d1), sse::dot(d2, d2), sse::dot(d1, d2), sse::dot(d1, r));
    let inverse = |value: f32| if value > f32::EPSILON { 1.0 / value } else { 0.0 };
    let f = sse::dot(d2, r);
    let denominator = a * e - b * b;
    let clamped = |value: f32| value.clamp(0.0, 1.0);
    let s = if f32::EPSILON > denominator { 0.5 } else { clamped((b * f - c * e) / denominator) };
    let t = clamped((b * s + f) * inverse(e));
    let s = clamped((b * t - c) * inverse(a));
    let away = (d1 * s + p1) - (d2 * t + p2);
    (sse::dot(away, away), s, t)
}
