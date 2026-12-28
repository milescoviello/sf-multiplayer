use super::bounds;
use crate::math::{Vec3, vec3};

const FLAT: f32 = 0.000_001;
const SAME_POINT: f32 = 0.001;
const LEAST_HALF: f32 = 0.01;

pub fn cleaned(points: &[Vec3]) -> Option<Vec<Vec3>> {
    if points.is_empty() {
        return None;
    }
    let (size, center) = match measured(points) {
        Measured::Thin(corners) => return Some(corners.to_vec()),
        Measured::Solid { size, center } => (size, center),
    };
    let shrink = size.map(|side| 1.0 / side);
    let center = center.multiply(shrink);
    let mut kept: Vec<Vec3> = vec![];
    for point in points.iter().map(|point| point.multiply(shrink)) {
        let same = kept.iter_mut().find(|other| {
            let apart = (point - **other).map(f32::abs);
            apart.x < SAME_POINT && apart.y < SAME_POINT && apart.z < SAME_POINT
        });
        match same {
            None => kept.push(point),
            Some(other) if (point - center).magnitude_squared() > (*other - center).magnitude_squared() => {
                *other = point;
            }
            Some(_) => {}
        }
    }
    let kept: Vec<Vec3> = kept.iter().map(|point| point.multiply(size)).collect();
    match measured(&kept) {
        Measured::Thin(corners) => Some(corners.to_vec()),
        Measured::Solid { .. } => Some(kept),
    }
}

enum Measured {
    Solid { size: Vec3, center: Vec3 },
    Thin([Vec3; 8]),
}

fn measured(points: &[Vec3]) -> Measured {
    let (lowest, highest) = bounds(points);
    let size = highest - lowest;
    let center = (lowest + highest) * 0.5;
    let sides = size.to_array();
    if points.len() >= 3 && sides.iter().all(|side| *side >= FLAT) {
        return Measured::Solid { size, center };
    }
    let shortest = sides.into_iter().filter(|side| *side > FLAT).reduce(f32::min);
    let half = match shortest {
        None => vec3(LEAST_HALF, LEAST_HALF, LEAST_HALF),
        Some(shortest) => size.map(|side| if side < FLAT { shortest * 0.05 } else { side * 0.5 }),
    };
    let (low, high) = (center - half, center + half);
    Measured::Thin([
        low,
        vec3(high.x, low.y, low.z),
        vec3(high.x, high.y, low.z),
        vec3(low.x, high.y, low.z),
        vec3(low.x, low.y, high.z),
        vec3(high.x, low.y, high.z),
        high,
        vec3(low.x, high.y, high.z),
    ])
}
