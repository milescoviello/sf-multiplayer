use super::unit;
use crate::hull::Face;
use crate::math::Vec3;

const SAME_FACE: f32 = 0.005;

type Triangle = [usize; 3];

const SIDES: [[usize; 2]; 3] = [[0, 1], [0, 2], [1, 2]];

pub fn merged(corners: &[Vec3], triangles: &[Triangle]) -> Option<Vec<Face>> {
    let borders = borders(corners, triangles)?;
    let middle = middle(corners, triangles);
    let mut seen = vec![false; triangles.len()];
    let mut faces = vec![];
    for start in 0..triangles.len() {
        if seen[start] {
            continue;
        }
        let mut patch = vec![];
        spread(start, &borders, &mut seen, &mut patch);
        let segments = patch.iter().flat_map(|triangle| {
            let sides = SIDES.iter().zip(&borders[*triangle]).filter(|(_, border)| border.is_edge);
            sides.map(|(side, _)| side.map(|corner| triangles[*triangle][corner]))
        });
        let mut ring = ring(segments.collect())?;
        let (mut normal, mut offset) = plane_of(corners, &ring);
        if triangle_normal(corners, triangles[start]).dot(normal) < 0.0 {
            (normal, offset) = (-normal, -offset);
            ring.reverse();
        }
        for corner in corners {
            offset = offset.min(-normal.dot(*corner));
        }
        if middle.dot(normal) + offset > 0.0 {
            (normal, offset) = (-normal, -offset);
            ring.reverse();
        }
        faces.push(Face { normal, offset, corners: ring, lowest: 0 });
    }
    Some(faces)
}

#[derive(Clone, Copy, Debug)]
struct Border {
    beyond: usize,
    is_edge: bool,
}

fn borders(corners: &[Vec3], triangles: &[Triangle]) -> Option<Vec<[Border; 3]>> {
    let across = |triangle: usize, [a, b]: [usize; 2]| {
        (0..triangles.len())
            .find(|other| *other != triangle && triangles[*other].contains(&a) && triangles[*other].contains(&b))
    };
    let border = |triangle: usize, side: [usize; 2]| {
        let beyond = across(triangle, side.map(|corner| triangles[triangle][corner]))?;
        let (one, other) = (triangle.min(beyond), triangle.max(beyond));
        let apex = *triangles[one].iter().find(|corner| !triangles[other].contains(corner))?;
        let [a, b] = [one, other].map(|index| triangle_normal(corners, triangles[index]));
        let height = corners[apex].dot(b) - corners[triangles[other][0]].dot(b);
        let is_edge = if height < 0.0 { angle(a, b) > SAME_FACE } else { a.dot(b) < -0.999 };
        Some(Border { beyond, is_edge })
    };
    let all = |triangle: usize| {
        let [a, b, c] = SIDES.map(|side| border(triangle, side));
        Some([a?, b?, c?])
    };
    (0..triangles.len()).map(all).collect()
}

fn spread(triangle: usize, borders: &[[Border; 3]], seen: &mut [bool], patch: &mut Vec<usize>) {
    if std::mem::replace(&mut seen[triangle], true) {
        return;
    }
    patch.push(triangle);
    for border in borders[triangle].iter().filter(|border| !border.is_edge) {
        spread(border.beyond, borders, seen, patch);
    }
}

fn ring(mut segments: Vec<[usize; 2]>) -> Option<Vec<usize>> {
    let same = |[a, b]: [usize; 2], [c, d]: [usize; 2]| (a, b) == (c, d) || (a, b) == (d, c);
    while let Some((first, second)) = (0..segments.len()).find_map(|first| {
        let twin = (first + 1..segments.len()).find(|second| same(segments[first], segments[*second]));
        twin.map(|second| (first, second))
    }) {
        segments.remove(second);
        segments.remove(first);
    }
    if segments.is_empty() {
        return None;
    }
    let mut ring = segments.remove(0).to_vec();
    while !segments.is_empty() {
        let end = *ring.last()?;
        let next = segments.iter().position(|segment| segment.contains(&end))?;
        let [a, b] = segments.remove(next);
        ring.push(if a == end { b } else { a });
    }
    ring.pop();
    Some(ring)
}

fn triangle_normal(corners: &[Vec3], triangle: Triangle) -> Vec3 {
    let [a, b, c] = triangle.map(|corner| corners[corner]);
    unit((b - a).cross(c - a))
}

fn plane_of(corners: &[Vec3], ring: &[usize]) -> (Vec3, f32) {
    let (mut normal, mut sum) = (Vec3::ZERO, Vec3::ZERO);
    for (at, corner) in ring.iter().enumerate() {
        let (a, b) = (corners[ring[(at + ring.len() - 1) % ring.len()]], corners[*corner]);
        normal.x += (a.y - b.y) * (a.z + b.z);
        normal.y += (a.z - b.z) * (a.x + b.x);
        normal.z += (a.x - b.x) * (a.y + b.y);
        sum += b;
    }
    let normal = unit(normal);
    (normal, -sum.dot(normal) / ring.len() as f32)
}

fn middle(corners: &[Vec3], triangles: &[Triangle]) -> Vec3 {
    let (mut sum, mut whole) = (Vec3::ZERO, 0.0);
    for triangle in triangles {
        let [a, b, c] = triangle.map(|corner| corners[corner]);
        let area = (a - b).cross(a - c).magnitude() * 0.5;
        sum += (a + b + c) * (1.0 / 3.0) * area;
        whole += area;
    }
    sum * (1.0 / whole)
}

fn angle(a: Vec3, b: Vec3) -> f32 {
    a.cross(b).magnitude().atan2(a.dot(b))
}
