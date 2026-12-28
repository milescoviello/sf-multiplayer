mod faces;
mod points;
mod weigh;
mod wrap;

use crate::hull::{Face, Hull};
use crate::math::{Mat33, Vec3};

#[derive(Clone, Debug, PartialEq)]
pub struct Convex {
    pub hull: Hull,
    pub lowest: Vec3,
    pub highest: Vec3,
    pub center: Vec3,
    pub mass: f32,
    pub inertia: Mat33,
    pub inner_radius: f32,
    pub inner_half: Vec3,
}

impl Convex {
    pub fn of(points: &[Vec3]) -> Option<Self> {
        let points = points::cleaned(points)?;
        let (corners, triangles) = wrap::wrapped(&points)?;
        let mut faces = faces::merged(&corners, &triangles)?;
        for face in &mut faces {
            face.lowest = lowest_along(&corners, face.normal);
        }
        let edges = faces_by_edge(&faces);
        let hull = Hull::new(corners, faces, edges);
        let (lowest, highest) = bounds(&hull.corners);
        let weighed = weigh::Weighed::of(&hull);
        let inner_radius = weigh::inner_radius(&hull, weighed.center);
        let inner_half = weigh::inner_half(&hull, weighed.center, highest - lowest, inner_radius);
        Some(Self {
            lowest,
            highest,
            center: weighed.center,
            mass: weighed.mass,
            inertia: weighed.inertia,
            inner_radius,
            inner_half,
            hull,
        })
    }
}

const RADIANS_PER_DEGREE: f32 = 0.017_453_292;

fn unit(v: Vec3) -> Vec3 {
    let length = v.magnitude();
    if length > 0.0 { v * (1.0 / length) } else { v }
}

fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    let around = |of: fn(f32, f32) -> f32| {
        points.iter().copied().reduce(|a, b| Vec3 { x: of(a.x, b.x), y: of(a.y, b.y), z: of(a.z, b.z) })
    };
    (around(f32::min).unwrap_or_default(), around(f32::max).unwrap_or_default())
}

fn lowest_along(corners: &[Vec3], normal: Vec3) -> usize {
    let heights = corners.iter().map(|corner| corner.dot(normal));
    heights.enumerate().reduce(|low, next| if next.1 < low.1 { next } else { low }).map_or(0, |(index, _)| index)
}

fn faces_by_edge(faces: &[Face]) -> Vec<[usize; 2]> {
    let mut sides = vec![];
    for (index, face) in faces.iter().enumerate() {
        for (at, corner) in face.corners.iter().enumerate() {
            let next = face.corners[(at + 1) % face.corners.len()];
            sides.push((*corner.min(&next), *corner.max(&next), index));
        }
    }
    sides.sort_by_key(|(first, second, _)| (*first, *second));
    sides.as_chunks().0.iter().map(|[one, other]| [one.2, other.2]).collect()
}
