use glam::{Vec2, Vec3};
use rapier2d::prelude::ColliderBuilder;
use sf_maps::Shape;

use crate::place::Place;

/// The fight happens on the plane x = 0. Whatever reaches into this thin slab around it is solid there; scenery
/// standing in front or behind isn't.
const HALF_SLAB: f32 = 0.25;
const ALIGNED: f32 = 0.9999;

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Rectangle { center: Vec2, half: Vec2, angle: f32 },
    Polygon(Vec<Vec2>),
    Ball { center: Vec2, radius: f32 },
    Capsule { from: Vec2, to: Vec2, radius: f32 },
}

pub struct Flat {
    pub outline: Outline,
    pub volume: f32,
}

pub fn flat(point: Vec3) -> Vec2 {
    Vec2::new(point.z, point.y)
}

pub fn flat_angle(place: &Place) -> f32 {
    let up = flat(place.rotation * Vec3::Y);
    (-up.x).atan2(up.y)
}

pub fn flatten(shape: &Shape, at: &Place) -> Option<Flat> {
    let largest = at.scale.abs().max_element();
    match shape {
        Shape::Box { center, size } => flatten_box(at, (*center).into(), Vec3::from(*size) * 0.5),
        Shape::Sphere { center, radius } => {
            let (center, radius) = (at.point((*center).into()), radius * largest);
            let reach = radius * radius - (center.x.abs() - HALF_SLAB).max(0.0).powi(2);
            let volume = 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
            (reach > 0.0)
                .then(|| Flat { outline: Outline::Ball { center: flat(center), radius: reach.sqrt() }, volume })
        }
        Shape::Capsule { center, radius, height, axis } => {
            let direction = Vec3::AXES[*axis as usize % 3];
            let along = height * (at.scale.abs() * direction).element_sum() * 0.5;
            let radius = radius * largest;
            let (middle, reach) = (at.point((*center).into()), at.rotation * direction * (along - radius).max(0.0));
            if middle.x.abs() > radius + HALF_SLAB {
                return None;
            }
            let outline = Outline::Capsule { from: flat(middle - reach), to: flat(middle + reach), radius };
            Some(Flat { outline, volume: std::f32::consts::PI * radius * radius * along * 2.0 })
        }
        Shape::Mesh { vertices, .. } => {
            let corners: Vec<Vec3> = vertices.iter().map(|vertex| at.point((*vertex).into())).collect();
            let all_pairs = (0..corners.len()).flat_map(|a| (0..a).map(move |b| (a, b)));
            polygon(&corners, all_pairs)
        }
    }
}

fn flatten_box(at: &Place, center: Vec3, half: Vec3) -> Option<Flat> {
    let center = at.point(center);
    let half = (half * at.scale).abs();
    let axes = Vec3::AXES.map(|axis| at.rotation * axis);
    if let Some(across) = axes.iter().position(|axis| axis.x.abs() > ALIGNED) {
        let (a, b) = ((across + 1) % 3, (across + 2) % 3);
        if center.x.abs() > half[across] + HALF_SLAB {
            return None;
        }
        let direction = flat(axes[a]);
        let outline = Outline::Rectangle {
            center: flat(center),
            half: Vec2::new(half[a], half[b]),
            angle: direction.y.atan2(direction.x),
        };
        return Some(Flat { outline, volume: 8.0 * half.element_product() });
    }
    let corner = |index: usize| {
        let sign = |bit: usize| if index & (1 << bit) == 0 { -1.0 } else { 1.0 };
        center + (0..3).map(|axis| axes[axis] * half[axis] * sign(axis)).sum::<Vec3>()
    };
    let corners: Vec<Vec3> = (0..8).map(corner).collect();
    let edges = (0..8_usize).flat_map(|from| (0..3).map(move |bit| (from, from ^ (1 << bit))));
    polygon(&corners, edges)
}

fn polygon(corners: &[Vec3], edges: impl Iterator<Item = (usize, usize)>) -> Option<Flat> {
    let mut points: Vec<Vec2> =
        corners.iter().filter(|corner| corner.x.abs() <= HALF_SLAB).map(|corner| flat(*corner)).collect();
    for (from, to) in edges {
        let (from, to) = (corners[from], corners[to]);
        for side in [-HALF_SLAB, HALF_SLAB] {
            if (from.x < side) != (to.x < side) {
                points.push(flat(from.lerp(to, (side - from.x) / (to.x - from.x))));
            }
        }
    }
    let extent = |axis: fn(&Vec3) -> f32| {
        let values = corners.iter().map(axis);
        values.clone().fold(f32::MIN, f32::max) - values.fold(f32::MAX, f32::min)
    };
    let volume = extent(|corner| corner.x) * extent(|corner| corner.y) * extent(|corner| corner.z);
    (points.len() >= 3).then_some(Flat { outline: Outline::Polygon(points), volume })
}

impl Outline {
    pub fn collider(&self, origin: Vec2, turned: f32) -> Option<ColliderBuilder> {
        let local = |point: Vec2| Vec2::from_angle(-turned).rotate(point - origin);
        Some(match self {
            Self::Rectangle { center, half, angle } => {
                ColliderBuilder::cuboid(half.x, half.y).translation(local(*center)).rotation(angle - turned)
            }
            Self::Polygon(points) => {
                let points: Vec<Vec2> = points.iter().map(|point| local(*point)).collect();
                ColliderBuilder::convex_hull(&points)?
            }
            Self::Ball { center, radius } => ColliderBuilder::ball(*radius).translation(local(*center)),
            Self::Capsule { from, to, radius } => {
                ColliderBuilder::capsule_from_endpoints(local(*from), local(*to), *radius)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    #[test]
    fn boxes_flatten_to_what_crosses_the_play_plane() {
        let shape = Shape::Box { center: [0.0; 3], size: [1.0, 2.0, 4.0] };
        let tilted =
            Place { position: Vec3::new(0.0, 5.0, 3.0), rotation: Quat::from_rotation_x(0.3), ..Place::ORIGIN };
        let Outline::Rectangle { center, half, angle } = flatten(&shape, &tilted).unwrap().outline else { panic!() };
        assert_eq!((center, half), (Vec2::new(3.0, 5.0), Vec2::new(1.0, 2.0)));
        let long_side = Vec2::from_angle(angle).rotate(Vec2::Y);
        assert!(long_side.perp_dot(flat(tilted.rotation * Vec3::Z)).abs() < 1e-5);
        assert!((flat_angle(&tilted) + 0.3).abs() < 1e-5);

        let behind = Place { position: Vec3::new(2.0, 0.0, 0.0), ..Place::ORIGIN };
        assert!(flatten(&shape, &behind).is_none());

        let turned = Place { rotation: Quat::from_rotation_y(0.5), ..Place::ORIGIN };
        let Outline::Polygon(points) = flatten(&shape, &turned).unwrap().outline else { panic!() };
        let widest = points.iter().map(|point| point.x.abs()).fold(0.0, f32::max);
        assert!((widest - 1.5005).abs() < 1e-3);
    }
}
