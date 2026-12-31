use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{cross, direction, length};
use sf_physics::unity::look_with_up;

use super::engine::Vec2;
use super::parameters::{EPSILON_CROSS_PRODUCT, EPSILON_INSIDE_TRIANGLE};
use crate::text_examples::matrix::Matrix;

const CORNERS: usize = 3;

pub struct FlatTriangle {
    to_flat: Matrix,
    corners: [Vec3; CORNERS],
}

impl FlatTriangle {
    pub fn new(corners: [Vec3; CORNERS]) -> Option<Self> {
        let [a, b, c] = corners;
        let normal = -cross(b - a, c - a);
        if length(normal) < EPSILON_CROSS_PRODUCT {
            return None;
        }
        let turned = look_with_up(direction(normal), direction(b - a));
        let to_flat = Matrix::trs(a, turned, vec3(1.0, 1.0, 1.0)).inverse();
        Some(Self { corners: corners.map(|corner| to_flat.multiply_point_3x4(corner)), to_flat })
    }

    pub fn is_touched_by(&self, others: [Vec3; CORNERS]) -> bool {
        let own = self.corners;
        let middle = self.to_flat.multiply_point_3x4((others[0] + others[1] + others[2]).map(|part| part / 3.0));
        let is_inside = middle.x >= 0.0
            && cross(own[2] - own[1], middle - own[1]).z <= 0.0
            && cross(own[0] - own[2], middle - own[2]).z <= 0.0;
        if is_inside {
            return true;
        }
        let others = others.map(|corner| self.to_flat.multiply_point_3x4(corner));
        let sides = |corners: [Vec3; CORNERS]| [0, 1, 2].map(|side| [corners[side], corners[(side + 1) % CORNERS]]);
        let crosses =
            |[a, b]: [Vec3; 2], [c, d]: [Vec3; 2]| intersect_edges_2d([a.x, a.y], [b.x, b.y], [c.x, c.y], [d.x, d.y]);
        sides(others).iter().any(|side| sides(own).iter().any(|own| crosses(*side, *own)))
    }
}

#[derive(Default)]
pub struct Fracturer {
    is_cancelled: AtomicBool,
    pub split_count: AtomicUsize,
    pub current_shared_face_hash: AtomicI32,
}

pub type Progress<'a> = &'a (dyn Fn(&str, &str, f32) + Sync);

impl Fracturer {
    pub(super) fn begin(&self) {
        self.is_cancelled.store(false, Ordering::Relaxed);
        self.split_count.store(0, Ordering::Relaxed);
    }

    pub(super) fn count_a_split(&self) {
        self.split_count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn cancel_fracturing(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_fracturing_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Relaxed)
    }
}

pub fn intersect_edges_2d(a1: Vec2, a2: Vec2, b1: Vec2, b2: Vec2) -> bool {
    let from_to = |[x1, y1]: Vec2, [x2, y2]: Vec2| [x2 - x1, y2 - y1];
    let (a, b, between) = (from_to(a1, a2), from_to(b1, b2), from_to(a1, b1));
    let across = cross_product_2d(a, b);
    if across < EPSILON_CROSS_PRODUCT {
        return false;
    }
    let (low, high) = (f64::from(EPSILON_INSIDE_TRIANGLE), 1.0 - f64::from(EPSILON_INSIDE_TRIANGLE));
    let is_inside = |share: f32| (low..=high).contains(&f64::from(share));
    is_inside(cross_product_2d(between, b) / across) && is_inside(cross_product_2d(between, a) / across)
}

fn cross_product_2d([ax, ay]: Vec2, [bx, by]: Vec2) -> f32 {
    (f64::from(ax) * f64::from(by) - f64::from(ay) * f64::from(bx)) as f32
}
