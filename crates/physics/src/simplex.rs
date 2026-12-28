use crate::math::Vec3;
use crate::sse;

const EPSILON: f32 = f32::EPSILON;
const FLAT: f32 = 1e-4;
const ALMOST_OUTSIDE: f32 = -1e-6;

#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub on_a: Vec3,
    pub on_b: Vec3,
    pub apart: Vec3,
    pub ids: [usize; 2],
}

pub fn nearest(corners: &mut Vec<Corner>) -> Vec3 {
    match corners.len() {
        2 => on_segment(corners),
        3 => on_triangle(corners),
        4 => on_tetrahedron(corners),
        _ => corners[0].apart,
    }
}

fn on_segment(corners: &mut Vec<Corner>) -> Vec3 {
    let (a, b) = (corners[0].apart, corners[1].apart);
    let edge = b - a;
    let length = sse::dot(edge, edge);
    if EPSILON >= length {
        corners.truncate(1);
        return a;
    }
    let share = (sse::dot(-a, edge) / length).clamp(0.0, 1.0);
    edge * share + a
}

fn on_triangle(corners: &mut Vec<Corner>) -> Vec3 {
    let [a, b, c] = [0, 1, 2].map(|index| corners[index].apart);
    let area = (b - a).cross(c - a);
    if EPSILON >= sse::dot(area, area) {
        corners.truncate(2);
        return on_segment(corners);
    }
    let (kept, nearest, _) = in_triangle([a, b, c]);
    *corners = kept.iter().map(|index| corners[*index]).collect();
    nearest
}

fn on_tetrahedron(corners: &mut Vec<Corner>) -> Vec3 {
    let [a, b, c, d] = [0, 1, 2, 3].map(|index| corners[index].apart);
    let normal = sse::normalized((b - a).cross(c - a));
    if FLAT > sse::dot(normal, d - a).abs() {
        corners.truncate(3);
        return on_triangle(corners);
    }
    let outside = outside_of_faces(a, b, c, d);
    if outside == [false; 4] {
        return Vec3::ZERO;
    }
    let faces = [[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2]];
    let mut best = (vec![0, 1, 2], Vec3::ZERO, f32::MAX);
    for (face, _) in faces.into_iter().zip(outside).filter(|(_, outside)| *outside) {
        let (kept, nearest, squared) = in_triangle(face.map(|index| corners[index].apart));
        if best.2 > squared {
            best = (kept.into_iter().map(|index| face[index]).collect(), nearest, squared);
        }
    }
    *corners = best.0.iter().map(|index| corners[*index]).collect();
    best.1
}

fn outside_of_faces(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [bool; 4] {
    let (ab, ac, ad, bd, bc) = (b - a, c - a, d - a, d - b, c - b);
    let normals = [ab.cross(ac), ac.cross(ad), ad.cross(ab), bd.cross(bc)];
    let near = [(a, d), (a, b), (a, c), (b, a)];
    std::array::from_fn(|face| {
        let (on_face, opposite) = near[face];
        sse::dot(normals[face], on_face) * sse::dot(normals[face], opposite) >= ALMOST_OUTSIDE
    })
}

fn in_triangle([a, b, c]: [Vec3; 3]) -> (Vec<usize>, Vec3, f32) {
    let (ab, ac) = (b - a, c - a);
    let normal = ab.cross(ac);
    let squared = sse::dot(normal, normal);
    if squared == 0.0 {
        return (vec![0, 1, 2], Vec3::ZERO, f32::MAX);
    }
    let found = |kept: &[usize], nearest: Vec3| (kept.to_vec(), nearest, sse::dot(nearest, nearest));
    let areas = [b.cross(c), c.cross(a), a.cross(b)].map(|cross| sse::dot(normal, cross));
    if areas.iter().all(|area| *area >= 0.0) {
        return found(&[0, 1, 2], normal * (sse::dot(normal, a) / squared));
    }
    let along = |corner: Vec3| (sse::dot(ab, -corner), sse::dot(ac, -corner));
    let ((d1, d2), (d3, d4), (d5, d6)) = (along(a), along(b), along(c));
    let share = |part: f32, whole: f32| part * if whole.abs() > EPSILON { 1.0 / whole } else { 0.0 };
    if 0.0 >= areas[2] && d1 >= 0.0 && 0.0 >= d3 {
        return found(&[0, 1], ab * share(d1, d1 - d3) + a);
    }
    if 0.0 >= areas[0] && d4 >= d3 && d5 >= d6 {
        let (before, after) = (d4 - d3, d5 - d6);
        return found(&[1, 2], (c - b) * share(before, before + after) + b);
    }
    if 0.0 >= areas[1] && d2 >= 0.0 && 0.0 >= d6 {
        return found(&[0, 2], ac * share(d2, d2 - d6) + a);
    }
    if 0.0 >= d1 && 0.0 >= d2 {
        return found(&[0], a);
    }
    if d3 >= 0.0 && d3 >= d4 { found(&[1], b) } else { found(&[2], c) }
}

pub fn on_both(corners: &[Corner], nearest: Vec3) -> [Vec3; 2] {
    match corners {
        [one] => [one.on_a, one.on_b],
        [one, two] => {
            let share = share_of_segment(nearest, one.apart, two.apart);
            [(two.on_a - one.on_a) * share + one.on_a, (two.on_b - one.on_b) * share + one.on_b]
        }
        [one, two, three, ..] => {
            let (v, w) = shares_of_triangle(nearest, one.apart, two.apart, three.apart);
            let blend = |one: Vec3, two: Vec3, three: Vec3| one + ((two - one) * v + (three - one) * w);
            [blend(one.on_a, two.on_a, three.on_a), blend(one.on_b, two.on_b, three.on_b)]
        }
        [] => [Vec3::ZERO; 2],
    }
}

fn share_of_segment(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let from_a = a - point;
    let edge = (b - point) - from_a;
    let squared = sse::dot(edge, edge);
    if squared > 0.0 { sse::dot(-from_a, edge) / squared } else { 0.0 }
}

fn shares_of_triangle(point: Vec3, a: Vec3, b: Vec3, c: Vec3) -> (f32, f32) {
    let (ab, ac, ap) = (b - a, c - a, point - a);
    let (d00, d01, d11) = (sse::dot(ab, ab), sse::dot(ab, ac), sse::dot(ac, ac));
    let (d20, d21) = (sse::dot(ap, ab), sse::dot(ap, ac));
    let area = d00 * d11 - d01 * d01;
    let scale = if area == 0.0 { 0.0 } else { 1.0 / area };
    ((d11 * d20 - d01 * d21) * scale, (d00 * d21 - d01 * d20) * scale)
}
