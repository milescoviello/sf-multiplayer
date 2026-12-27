use crate::gjk::WarmStart;
use crate::math::{Quat, Transform, Vec3};
use crate::sse::{self, Frame};

pub const MOST_POINTS: usize = 4;
const MOVED_TOO_FAR: [f32; 5] = [0.5, 0.125, 0.25, 0.375, 0.375];
const TURNED_TOO_FAR: [f32; 5] = [0.9998, 0.9999, 0.9999, 0.9999, 0.9999];
const SEGMENT_MOVED_TOO_FAR: [f32; 3] = [0.5, 0.75, 0.75];
const SEGMENT_TURNED_TOO_FAR: [f32; 3] = [0.9995, 0.9997, 0.9997];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub on_a: Vec3,
    pub on_b: Vec3,
    pub normal_in_b: Vec3,
    pub separation: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub point: Vec3,
    pub normal: Vec3,
    pub separation: f32,
}

#[derive(Clone, Debug)]
pub struct Manifold {
    pub points: Vec<Point>,
    relative: Transform,
    pub warm: WarmStart,
}

impl Default for Manifold {
    fn default() -> Self {
        let nowhere = Vec3::ZERO.map(|_| f32::MAX);
        let relative = Transform { rotation: Quat::IDENTITY, position: nowhere };
        Self { points: vec![], relative, warm: vec![] }
    }
}

impl Manifold {
    pub fn refresh(&mut self, a_to_b: &Frame, slides_off_at: f32) {
        let most_squared = slides_off_at * slides_off_at;
        for index in (0..self.points.len()).rev() {
            let point = self.points[index];
            let a_in_b = a_to_b.point(point.on_a);
            let separation = sse::dot(a_in_b - point.on_b, point.normal_in_b);
            let projected = a_in_b - point.normal_in_b * separation;
            let slid = point.on_b - projected;
            if sse::dot(slid, slid) > most_squared {
                self.points.swap_remove(index);
            } else {
                self.points[index].separation = separation;
            }
        }
    }

    pub fn is_outdated(&self, relative: &Transform, margin: f32) -> bool {
        let count = self.points.len();
        self.has_moved(relative, margin * MOVED_TOO_FAR[count], TURNED_TOO_FAR[count])
    }

    pub fn is_outdated_segment(&self, relative: &Transform, margin: f32) -> bool {
        let count = self.points.len();
        self.has_moved(relative, margin * SEGMENT_MOVED_TOO_FAR[count], SEGMENT_TURNED_TOO_FAR[count])
    }

    fn has_moved(&self, relative: &Transform, too_far: f32, turned_too_far: f32) -> bool {
        let moved = sse::largest((relative.position - self.relative.position).map(f32::abs));
        moved > too_far || turned_too_far > sse::dot4(relative.rotation, self.relative.rotation)
    }

    pub fn remember(&mut self, relative: Transform) {
        self.relative = relative;
    }

    pub fn replace(&mut self, found: &[Point]) {
        self.points = if found.len() <= MOST_POINTS { found.to_vec() } else { four_of(found) };
    }

    pub fn add(&mut self, new: Point, same_within: f32) {
        let squared = |v: Vec3| sse::dot(v, v);
        let apart = |old: &Point| squared(old.on_b - new.on_b).min(squared(old.on_a - new.on_a));
        if let Some(old) = self.points.iter_mut().find(|old| same_within * same_within > apart(old)) {
            *old = new;
        } else {
            self.points.push(new);
            if self.points.len() > MOST_POINTS {
                self.points = four_of(&self.points);
            }
        }
    }

    pub fn replace_two(&mut self, found: &[Point]) {
        self.points = if found.len() <= 2 { found.to_vec() } else { two_of(found) };
    }

    pub fn add_to_two(&mut self, new: Point, same_within: f32) {
        let squared = |v: Vec3| sse::dot(v, v);
        let apart = |old: &Point| squared(old.on_b - new.on_b);
        if let Some(old) = self.points.iter_mut().find(|old| same_within * same_within > apart(old)) {
            *old = new;
            return;
        }
        let [first, second] = self.points[..] else {
            self.points.push(new);
            return;
        };
        let (from_first, from_second) = (squared(first.on_b - new.on_b), squared(second.on_b - new.on_b));
        self.points[usize::from(from_first > from_second)] = new;
    }

    pub fn normal(&self, b: &Transform) -> Vec3 {
        let total = self.points[1..].iter().fold(self.points[0].normal_in_b, |sum, point| sum + point.normal_in_b);
        sse::normalized(sse::rotate(b.rotation, total))
    }
}

fn four_of(found: &[Point]) -> Vec<Point> {
    let mut left: Vec<usize> = (0..found.len()).collect();
    let apart = |from: usize, to: usize| found[to].on_b - found[from].on_b;
    let mut deepest = 0;
    for (index, point) in found.iter().enumerate().skip(1) {
        if found[deepest].separation > point.separation {
            deepest = index;
        }
    }
    let first = left.remove(deepest);
    let farthest = best(&left, |index| {
        let away = apart(first, index);
        sse::dot(away, away)
    });
    let second = left.remove(farthest);
    let side = apart(first, second).cross(found[first].normal_in_b);
    let squared = sse::dot(side, side);
    let side = if squared > 0.0 { side.map(|part| part / squared.sqrt()) } else { found[first].normal_in_b };
    let reach = |index: usize| sse::dot(apart(first, index), side);
    let (one, other) = (best(&left, reach), best(&left, |index| -reach(index)));
    let (reach_one, reach_other) = (reach(left[one]), reach(left[other]));
    let mut other_point = left[other];
    let third = left.remove(one);
    if reach_other * reach_one > 0.0 {
        other_point = left[best(&left, reach)];
    }
    [first, second, third, other_point].map(|index| found[index]).to_vec()
}

fn two_of(found: &[Point]) -> Vec<Point> {
    let deepest = (1..found.len())
        .fold(0, |deepest, index| if found[deepest].separation > found[index].separation { index } else { deepest });
    let away = |index: usize| {
        let apart = found[index].on_b - found[deepest].on_b;
        sse::dot(apart, apart)
    };
    let farthest =
        (1..found.len()).fold(0, |farthest, index| if away(index) > away(farthest) { index } else { farthest });
    vec![found[deepest], found[farthest]]
}

fn best(left: &[usize], value: impl Fn(usize) -> f32) -> usize {
    let mut found = 0;
    for index in 1..left.len() {
        if value(left[index]) > value(left[found]) {
            found = index;
        }
    }
    found
}
