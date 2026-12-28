use crate::epa;
use crate::gjk::{self, Block, Moved, Nearest, Outcome};
use crate::manifold::{Contact, Manifold, Point};
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::sse::{self, Frame};

const MARGIN_SHARE: f32 = 0.15;
const KEEPS_A_POINT: f32 = 0.8;
const REPLACES_A_POINT: f32 = 0.05;
const LEAST_MARGIN_SHARE: f32 = 0.05;
const PARALLEL: f32 = 1e-6;

pub fn margin(half: Vec3) -> f32 {
    sse::smallest(half) * MARGIN_SHARE
}

pub fn contacts(
    manifold: &mut Manifold,
    [half_a, half_b]: [Vec3; 2],
    [a, b]: [&Transform; 2],
    reach: f32,
) -> Vec<Contact> {
    let relative = sse::relative(b, a);
    let margin = margin(half_a).min(margin(half_b));
    let before = manifold.points.len();
    manifold.refresh(&Frame::of(&relative), margin * KEEPS_A_POINT);
    if manifold.points.len() == before && !manifold.is_outdated(&relative, margin) {
        if before == 0 {
            return vec![];
        }
        let normal = manifold.normal(b);
        let contact =
            |point: &Point| Contact { point: sse::point(b, point.on_b), normal, separation: point.separation };
        return manifold.points.iter().map(contact).collect();
    }
    manifold.remember(relative);
    let frames = [Frame::of(a), Frame::of(b)];
    let Some(found) = generate([half_a, half_b], &frames, reach) else { return vec![] };
    if found.is_empty() {
        return one_by_distance(manifold, [half_a, half_b], &Frame::of(&relative), b, reach, margin * REPLACES_A_POINT);
    }
    manifold.replace(&found);
    let normal = frames[1].rotate(manifold.points[0].normal_in_b);
    let contact = |point: &Point| Contact { point: frames[1].point(point.on_b), normal, separation: point.separation };
    manifold.points.iter().map(contact).collect()
}

fn part(v: Vec3, axis: usize) -> f32 {
    [v.x, v.y, v.z][axis]
}

fn generate([half_a, half_b]: [Vec3; 2], [a, b]: &[Frame; 2], reach: f32) -> Option<Vec<Point>> {
    let b_in_a = a.relative(b);
    let columns = b_in_a.rotation.columns;
    let rows = sse::transposed(&b_in_a.rotation).columns;
    let widened = |axes: [Vec3; 3]| axes.map(|axis| axis.map(|part| part.abs() + PARALLEL));
    let (wide_columns, wide_rows) = (widened(columns), widened(rows));
    let spread = |axis: Vec3, half: Vec3| {
        let reached = axis.multiply(half);
        reached.x + (reached.y + reached.z)
    };
    let at = b_in_a.position;
    let mut offsets = [0.0; 6];
    let mut overlaps = [0.0; 6];
    for axis in 0..3 {
        offsets[axis] = part(at, axis);
        overlaps[axis] = (part(half_a, axis) + spread(wide_rows[axis], half_b)) - offsets[axis].abs() + reach;
        offsets[axis + 3] = sse::dot(at, columns[axis]);
        overlaps[axis + 3] =
            (spread(wide_columns[axis], half_a) + part(half_b, axis)) - offsets[axis + 3].abs() + reach;
    }
    if overlaps.iter().any(|overlap| 0.0 > *overlap)
        || edges_apart(at, columns, wide_columns, wide_rows, half_a, half_b, reach)
    {
        return None;
    }
    let mut feature = 0;
    for candidate in 1..6 {
        if overlaps[feature] > overlaps[candidate] {
            feature = candidate;
        }
    }
    Some(face_contacts(feature, offsets[feature], [half_a, half_b], [a, b], reach))
}

pub fn whole(half: Vec3) -> Block {
    Block { core: half, margin: 0.0, least_margin: sse::smallest(half) * LEAST_MARGIN_SHARE }
}

fn one_by_distance(
    manifold: &mut Manifold,
    halves: [Vec3; 2],
    a_to_b: &Frame,
    b: &Transform,
    reach: f32,
    same_within: f32,
) -> Vec<Contact> {
    let block = |half: Vec3| {
        let least = sse::smallest(half);
        let margin = least * MARGIN_SHARE;
        Block { core: half.map(|part| part - margin), margin, least_margin: least * LEAST_MARGIN_SHARE }
    };
    let [shape, other] = halves.map(block);
    let cut_corner = |block: &Block| sse::length(vec3(block.margin, block.margin, block.margin)) - block.margin;
    let reach = reach.max(cut_corner(&shape)).max(cut_corner(&other));
    let moved = Moved { shape: &shape, frame: a_to_b };
    let mut warm = Vec::new();
    let nearest = match gjk::nearest(&moved, &other, a_to_b.position, reach, &mut warm, false) {
        Outcome::Touching(nearest) => nearest,
        Outcome::Overlapping => {
            let [shape, other] = halves.map(whole);
            match epa::deepest_of_whole(&Moved { shape: &shape, frame: a_to_b }, &other, &warm) {
                Some((nearest, true)) => from_its_points(&nearest),
                _ => return vec![],
            }
        }
        Outcome::Apart | Outcome::Unsure => return vec![],
    };
    let point = Point {
        on_a: a_to_b.point_inverse(nearest.on_a),
        on_b: nearest.on_b,
        normal_in_b: nearest.normal,
        separation: nearest.depth,
    };
    manifold.add(point, same_within);
    let normal = sse::rotate(b.rotation, nearest.normal);
    let contact = |point: &Point| Contact { point: sse::point(b, point.on_b), normal, separation: point.separation };
    manifold.points.iter().map(contact).collect()
}

/// For two boxes the engine keeps only the points of the deepest overlap and takes normal and depth from them.
fn from_its_points(found: &Nearest) -> Nearest {
    let through = found.on_b - found.on_a;
    let depth = sse::length(through);
    Nearest { normal: through.map(|part| part / depth), depth: -depth, ..*found }
}

fn edges_apart(
    at: Vec3,
    columns: [Vec3; 3],
    wide_columns: [Vec3; 3],
    wide_rows: [Vec3; 3],
    half_a: Vec3,
    half_b: Vec3,
    reach: f32,
) -> bool {
    let others = [[1, 2], [0, 2], [0, 1]];
    let apart = |i: usize, j: usize| {
        let (k, l) = ([1, 2, 0][i], [2, 0, 1][i]);
        let distance = (part(columns[j], k) * part(at, l) - part(columns[j], l) * part(at, k)).abs();
        let [p, q] = others[i];
        let [r, s] = others[j];
        let on_a = part(wide_columns[j], q) * part(half_a, p) + part(wide_columns[j], p) * part(half_a, q);
        let on_b = part(wide_rows[i], s) * part(half_b, r) + part(wide_rows[i], r) * part(half_b, s);
        distance > (on_a + on_b) + reach
    };
    (0..3).any(|i| (0..3).any(|j| apart(i, j)))
}

fn face_contacts(
    feature: usize,
    offset: f32,
    [half_a, half_b]: [Vec3; 2],
    [a, b]: [&Frame; 2],
    reach: f32,
) -> Vec<Point> {
    let on_b = feature >= 3;
    let axis = feature % 3;
    let (owner, half, other, other_half) = if on_b { (b, half_b, a, half_a) } else { (a, half_a, b, half_b) };
    let [x, y, z] = owner.rotation.columns;
    let toward = 0.0 >= offset;
    let axes = match (axis, toward != on_b) {
        (0, true) => [-z, y, x],
        (0, false) => [z, y, -x],
        (1, true) => [x, -z, y],
        (1, false) => [x, z, -y],
        (_, true) => [x, y, z],
        (_, false) => [x, -y, -z],
    };
    let face = owner.rotation.columns[axis];
    let normal = if toward { face } else { -face };
    let step = face * part(half, axis);
    let position = if toward == on_b { step + owner.position } else { owner.position - step };
    let plane = Frame { rotation: Mat33 { columns: axes }, position };
    let sides = match axis {
        0 => [half.z, half.y],
        1 => [half.x, half.z],
        _ => [half.x, half.y],
    };
    let local_normal = plane.rotate_inverse(normal);
    let facing = if on_b { local_normal } else { -local_normal };
    let (corners, incident) = incident_face(facing, &plane.relative(other), other_half);
    let found = clipped(sides, corners, incident, reach);
    let (to_a, to_b) = (a.relative(&plane), b.relative(&plane));
    let normal_in_b = to_b.rotate(local_normal);
    let point = |(on_plane, on_other, separation): (Vec3, Vec3, f32)| {
        let (in_a, in_b) = if on_b { (on_other, on_plane) } else { (on_plane, on_other) };
        Point { on_a: to_a.point(in_a), on_b: to_b.point(in_b), normal_in_b, separation }
    };
    found.into_iter().map(point).collect()
}

fn incident_face(facing: Vec3, other: &Frame, half: Vec3) -> ([Vec3; 4], Vec3) {
    let axes = other.rotation.columns;
    let along = axes.map(|axis| sse::dot(axis, facing));
    let steep = along.map(f32::abs);
    let face = if steep[0] >= steep[1] && steep[0] >= steep[2] {
        0
    } else if steep[1] >= steep[2] {
        1
    } else {
        2
    };
    let forward = along[face] > 0.0;
    let normal = if forward { -axes[face] } else { axes[face] };
    let half_of = |axis: usize| if axis == face && forward { -part(half, axis) } else { part(half, axis) };
    let reached: [Vec3; 3] = std::array::from_fn(|axis| axes[axis] * half_of(axis));
    let [p, q] = [[1, 2], [0, 2], [0, 1]][face];
    let middle = other.position + reached[face];
    let (sum, difference) = (reached[p] + reached[q], reached[p] - reached[q]);
    ([middle + sum, middle + difference, middle - sum, middle - difference], normal)
}

type Clipped = (Vec3, Vec3, f32);

fn clipped([wide, high]: [f32; 2], corners: [Vec3; 4], incident: Vec3, reach: f32) -> Vec<Clipped> {
    let mut found: Vec<Clipped> = Vec::new();
    let flat = |v: Vec3| vec3(v.x, v.y, 0.0);
    let deep = corners.map(|corner| reach > -corner.z);
    let inside = corners.map(|corner| wide >= corner.x.abs() && high >= corner.y.abs());
    for (corner, _) in corners.iter().zip(0..4).filter(|(_, index)| deep[*index] && inside[*index]) {
        found.push((flat(*corner), *corner, -corner.z));
    }
    if found.len() == 4 {
        return found;
    }
    let low = corners.into_iter().fold(vec3(f32::MAX, f32::MAX, f32::MAX), sse::min);
    let top = corners.into_iter().fold(vec3(-f32::MAX, -f32::MAX, -f32::MAX), sse::max);
    for (x, y) in [(wide, high), (wide, -high), (-wide, high), (-wide, -high)] {
        let own = vec3(x, y, 0.0);
        if contains(&corners, own, low, top) {
            let depth = sse::dot(incident, corners[0] - own) / incident.z;
            if reach > -depth {
                found.push((own, vec3(x, y, depth), -depth));
            }
        }
    }
    let (most, least) = (vec3(wide, high, f32::MAX), vec3(-wide, -high, -(reach + f32::EPSILON)));
    let mut end = 3;
    for start in 0..4 {
        let (from, whole) = (corners[start], corners[end] - corners[start]);
        let kept = [deep[start] && inside[start], deep[end] && inside[end]];
        if (deep[start] || deep[end])
            && kept != [true, true]
            && let Some(cut) = segment_in_box(from, whole, most, least)
        {
            for (at, _) in cut.into_iter().zip(kept).filter(|(_, kept)| !kept) {
                let point = whole * at + from;
                found.push((flat(point), point, -point.z));
            }
        }
        end = start;
    }
    found
}

fn segment_in_box(from: Vec3, whole: Vec3, most: Vec3, least: Vec3) -> Option<[f32; 2]> {
    let mut near = [0.0; 3];
    let mut far = [0.0; 3];
    for axis in 0..3 {
        let (start, length, most, least) = (part(from, axis), part(whole, axis), part(most, axis), part(least, axis));
        let parallel = PARALLEL > length.abs();
        if parallel && (start > most || least > start) {
            return None;
        }
        let inverse = sse::reciprocal_estimate(length);
        let (one, other) =
            if parallel { (0.0, f32::MAX) } else { ((least - start) * inverse, (most - start) * inverse) };
        (near[axis], far[axis]) = (one.min(other), one.max(other));
    }
    let enters = near[0].max(near[1]).max(near[2]).max(0.0);
    let leaves = far[0].min(far[1]).min(far[2]).min(1.0);
    (enters <= leaves && enters <= 1.0).then_some([enters, leaves])
}

pub fn contains(corners: &[Vec3], point: Vec3, low: Vec3, top: Vec3) -> bool {
    if low.x > point.x || low.y > point.y || point.x > top.x || point.y > top.y {
        return false;
    }
    let mut crossings = 0;
    let mut end = corners.len() - 1;
    for start in 0..corners.len() {
        let (from, to) = (corners[end], corners[start]);
        end = start;
        if (from.y > point.y) == (to.y > point.y) {
            continue;
        }
        let rise = to.y - from.y;
        let edge = (point.y - from.y) * (to.x - from.x) + (from.x + f32::EPSILON) * rise;
        let own = point.x * rise;
        if if rise > 0.0 { edge >= own } else { own >= edge } {
            if crossings == 1 {
                return false;
            }
            crossings += 1;
        }
    }
    crossings > 0
}
