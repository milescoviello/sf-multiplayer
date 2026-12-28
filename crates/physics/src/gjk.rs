use crate::math::{Vec3, vec3};
use crate::simplex::{self, Corner};
use crate::sse::{self, Frame};

const CLOSE_ENOUGH: f32 = 1.0 - 0.000_4;
const OVERLAP_SHARE: f32 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct Support {
    pub point: Vec3,
    pub id: usize,
}

pub trait Convex {
    fn support(&self, direction: Vec3) -> Support;
    fn corner(&self, id: usize) -> Vec3;
    fn margin(&self) -> f32;
    fn least_margin(&self) -> f32;
    fn is_round(&self) -> bool;

    fn cut_off(&self, _id: usize) -> f32 {
        0.0
    }
}

pub struct Block {
    pub core: Vec3,
    pub margin: f32,
    pub least_margin: f32,
}

pub struct Moved<'a> {
    pub shape: &'a Block,
    pub frame: &'a Frame,
}

impl Convex for Block {
    fn support(&self, direction: Vec3) -> Support {
        let bit = |part: f32, bit: usize| if part > 0.0 { bit } else { 0 };
        let id = bit(direction.x, 1) | bit(direction.y, 2) | bit(direction.z, 4);
        Support { point: self.corner(id), id }
    }

    fn corner(&self, id: usize) -> Vec3 {
        let side = |bit: usize, half: f32| if id & bit == 0 { -half } else { half };
        vec3(side(1, self.core.x), side(2, self.core.y), side(4, self.core.z))
    }

    fn margin(&self) -> f32 {
        self.margin
    }

    fn least_margin(&self) -> f32 {
        self.least_margin
    }

    fn is_round(&self) -> bool {
        false
    }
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
        self.shape.margin
    }

    fn least_margin(&self) -> f32 {
        self.shape.least_margin
    }

    fn is_round(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Nearest {
    pub on_a: Vec3,
    pub on_b: Vec3,
    pub normal: Vec3,
    pub depth: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Outcome {
    Apart,
    Touching(Nearest),
    Unsure,
    Overlapping,
}

pub type WarmStart = Vec<[usize; 2]>;

pub fn nearest(
    a: &(impl Convex + ?Sized),
    b: &(impl Convex + ?Sized),
    toward: Vec3,
    mut reach: f32,
    warm: &mut WarmStart,
    core_points: bool,
) -> Outcome {
    let overlap = a.least_margin().min(b.least_margin()) * OVERLAP_SHARE;
    let margins = a.margin() + b.margin();
    let mut closest = if sse::dot(toward, toward) > 0.0 { toward } else { vec3(1.0, 0.0, 0.0) };
    let mut direction = sse::normalized(closest);
    let mut distance = f32::MAX;
    let mut goes_on = true;
    let mut corners: Vec<Corner> = Vec::with_capacity(4);
    corners.extend(warm.iter().map(|ids| corner_of(a.corner(ids[0]), b.corner(ids[1]), *ids)));
    if !corners.is_empty() {
        closest = simplex::nearest(&mut corners);
        distance = sse::length(closest);
        direction = closest.map(|part| part / distance);
        goes_on = distance > overlap;
    }
    let (mut before, mut distance_before) = (closest, distance);
    let mut shrinks = true;
    while goes_on {
        (before, distance_before) = (closest, distance);
        let (on_a, on_b) = (a.support(-closest), b.support(closest));
        let corner = corner_of(on_a.point, on_b.point, [on_a.id, on_b.id]);
        let along = sse::dot(direction, corner.apart);
        reach = reach.max(a.cut_off(on_a.id)).max(b.cut_off(on_b.id));
        let limit = margins + reach;
        let has_settled = along > distance * CLOSE_ENOUGH;
        if has_settled || along > limit && !corners.is_empty() {
            *warm = ids_of(&corners[..corners.len() - usize::from(core_points)]);
            if !has_settled || distance > limit {
                return Outcome::Apart;
            }
            return Outcome::Touching(found((a, b), &corners, closest, direction, distance, core_points));
        }
        corners.push(corner);
        closest = simplex::nearest(&mut corners);
        distance = sse::length(closest);
        direction = closest.map(|part| part / distance);
        shrinks = distance_before > distance;
        goes_on = distance > overlap && shrinks;
    }
    if shrinks {
        *warm = ids_of(&corners);
        return Outcome::Overlapping;
    }
    *warm = ids_of(&corners[..corners.len() - 1]);
    let normal = before.map(|part| part / distance_before);
    let last = found((a, b), &corners, before, normal, distance_before, core_points);
    if core_points && margins + reach >= distance_before { Outcome::Touching(last) } else { Outcome::Unsure }
}

fn corner_of(on_a: Vec3, on_b: Vec3, ids: [usize; 2]) -> Corner {
    Corner { on_a, on_b, apart: on_a - on_b, ids }
}

fn ids_of(corners: &[Corner]) -> WarmStart {
    corners.iter().map(|corner| corner.ids).collect()
}

fn found<A: Convex + ?Sized, B: Convex + ?Sized>(
    (a, b): (&A, &B),
    corners: &[Corner],
    closest: Vec3,
    normal: Vec3,
    distance: f32,
    core_points: bool,
) -> Nearest {
    let [on_a, on_b] = simplex::on_both(corners, closest);
    let own = if core_points && a.is_round() { 0.0 } else { a.margin() };
    let other = if core_points && b.is_round() { 0.0 } else { b.margin() };
    Nearest { on_a: on_a - normal * own, on_b: normal * other + on_b, normal, depth: distance - (own + other) }
}
