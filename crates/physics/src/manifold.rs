use crate::gjk::WarmStart;
use crate::math::{Quat, Transform, Vec3};
use crate::sse::{self, Frame};

pub const MOST_POINTS: usize = 4;
const MOVED_TOO_FAR: [f32; 5] = [0.5, 0.125, 0.25, 0.375, 0.375];
const TURNED_TOO_FAR: [f32; 5] = [0.9998, 0.9999, 0.9999, 0.9999, 0.9999];
const SEGMENT_MOVED_TOO_FAR: [f32; 3] = [0.5, 0.5, 0.75];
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
        moved > too_far || sse::is_dot4_below(relative.rotation, self.relative.rotation, turned_too_far)
    }

    pub fn remember(&mut self, relative: Transform) {
        self.relative = relative;
    }

    pub fn replace(&mut self, found: &[Point]) {
        self.points = if found.len() <= MOST_POINTS { found.to_vec() } else { four_of(found) };
    }

    pub fn add(&mut self, new: Point, same_within: f32) {
        let squared = |v: Vec3| sse::dot(v, v);
        let apart = |old: &Point| squared(old.on_b - new.on_b);
        if let Some(old) = self.points.iter_mut().find(|old| same_within * same_within > apart(old)) {
            *old = new;
        } else {
            self.points.push(new);
            if self.points.len() > MOST_POINTS {
                self.points = without_one(&self.points);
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

fn without_one(five: &[Point]) -> Vec<Point> {
    let mut left: Vec<Point> = five.to_vec();
    let newest = left.len() - 1;
    let mut deepest = newest;
    for index in 0..newest {
        if left[deepest].separation > left[index].separation {
            deepest = index;
        }
    }
    let squared = |v: Vec3| sse::dot(v, v);
    let first = left.remove(deepest);
    let second = left.remove(best_of(&left, |point| squared(point.on_b - first.on_b)));
    let third = left.remove(best_of(&left, |point| squared(away_from_segment(first.on_b, second.on_b, point.on_b))));
    let triangle = [first, second, third].map(|point| point.on_b);
    let farther = |best: (Option<usize>, f32), index: usize| {
        let away = squared(away_from_triangle(triangle, left[index].on_b));
        if away > best.1 { (Some(index), away) } else { best }
    };
    let Some(next) = (0..left.len()).fold((None, 0.0), farther).0 else { return vec![first, second, third] };
    let fourth = left.remove(next);
    let mut kept = vec![first, second, third, fourth];
    let dropped = left[0];
    let nearest = best_of(&kept, |point| -squared(point.on_a - dropped.on_a));
    if kept[nearest].separation > dropped.separation {
        kept[nearest] = dropped;
    }
    kept
}

fn best_of(points: &[Point], value: impl Fn(&Point) -> f32) -> usize {
    let mut found = 0;
    for index in 1..points.len() {
        if value(&points[index]) > value(&points[found]) {
            found = index;
        }
    }
    found
}

fn away_from_segment(a: Vec3, b: Vec3, point: Vec3) -> Vec3 {
    let (along, away) = (b - a, point - a);
    let length = sse::dot(along, along);
    let share = if length == 0.0 { 0.0 } else { (sse::dot(away, along) / length).clamp(0.0, 1.0) };
    away - along * share
}

fn away_from_triangle([a, b, c]: [Vec3; 3], point: Vec3) -> Vec3 {
    let (ab, ac) = (b - a, c - a);
    let along = |from: Vec3| (sse::dot(ab, point - from), sse::dot(ac, point - from));
    let ((d1, d2), (d3, d4), (d5, d6)) = (along(a), along(b), along(c));
    if 0.0 > d1 && 0.0 > d2 {
        return point - a;
    }
    if d3 >= 0.0 && d3 >= d4 {
        return point - b;
    }
    if d6 >= 0.0 && d6 >= d5 {
        return point - c;
    }
    if 0.0 > d1 * d4 - d3 * d2 && d1 >= 0.0 && 0.0 > d3 {
        return point - (ab * (d1 / (d1 - d3)) + a);
    }
    if 0.0 > d3 * d6 - d5 * d4 && d4 >= d3 && d5 >= d6 {
        return point - ((c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6))) + b);
    }
    if 0.0 > d5 * d2 - d1 * d6 && d2 >= 0.0 && 0.0 > d6 {
        return point - (ac * (d2 / (d2 - d6)) + a);
    }
    let (va, vb, vc) = (d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2);
    let share = 1.0 / (va + (vb + vc));
    point - (a + (ab * (vb * share) + ac * (vc * share)))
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
    let apart = |one: usize, other: usize| {
        let away = found[one].on_b - found[other].on_b;
        sse::dot(away, away)
    };
    let deeper = (0..found.len()).filter(|index| ![deepest, farthest].contains(index)).rfind(|index| {
        apart(deepest, *index) > apart(farthest, *index) && found[farthest].separation > found[*index].separation
    });
    vec![found[deepest], found[deeper.unwrap_or(farthest)]]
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
