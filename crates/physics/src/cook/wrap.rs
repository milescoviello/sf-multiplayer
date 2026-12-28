use super::{RADIANS_PER_DEGREE, bounds, unit};
use crate::math::{Vec3, vec3};

const LEAST_VOLUME: f32 = 1e-20;
const TOLERANCE_PER_SIZE: f32 = 0.001;
const MOST_CORNERS: usize = 256;

pub fn wrapped(points: &[Vec3]) -> Option<(Vec<Vec3>, Vec<[usize; 3]>)> {
    let wrap = Wrap::around(points)?;
    let mut corners = vec![];
    let mut places = vec![None; points.len()];
    let triangles = wrap.triangles.iter().flatten().map(|triangle| {
        triangle.corners.map(|corner| {
            *places[corner].get_or_insert_with(|| {
                corners.push(points[corner]);
                corners.len() - 1
            })
        })
    });
    let triangles = triangles.collect();
    Some((corners, triangles))
}

#[derive(Clone, Debug)]
struct Triangle {
    corners: [usize; 3],
    across: [usize; 3],
    highest: Option<usize>,
    rise: f32,
}

impl Triangle {
    fn has(&self, corner: usize) -> bool {
        self.corners.contains(&corner)
    }

    fn doubled_area(&self, points: &[Vec3]) -> Vec3 {
        let [a, b, c] = self.corners.map(|corner| points[corner]);
        (b - a).cross(c - b)
    }

    fn normal(&self, points: &[Vec3]) -> Vec3 {
        let normal = self.doubled_area(points);
        let length = normal.magnitude();
        if length == 0.0 { vec3(1.0, 0.0, 0.0) } else { normal * (1.0 / length) }
    }

    fn is_below(&self, points: &[Vec3], point: Vec3, tolerance: f32) -> bool {
        self.normal(points).dot(point - points[self.corners[0]]) > tolerance
    }

    fn side(&self, a: usize, b: usize) -> usize {
        let found = (0..3).find(|side| {
            let (from, to) = (self.corners[*side], self.corners[(side + 1) % 3]);
            (from, to) == (a, b) || (from, to) == (b, a)
        });
        (found.expect("an edge of this triangle") + 2) % 3
    }
}

struct Wrap<'a> {
    points: &'a [Vec3],
    triangles: Vec<Option<Triangle>>,
    outermost: Outermost<'a>,
}

impl<'a> Wrap<'a> {
    fn around(points: &'a [Vec3]) -> Option<Self> {
        if points.len() < 4 {
            return None;
        }
        let (lowest, highest) = bounds(points);
        let size = highest - lowest;
        let tolerance = size.magnitude() * TOLERANCE_PER_SIZE;
        let mut outermost = Outermost { points, sure: vec![false; points.len()] };
        let first = first_four(&mut outermost, size)?;
        let [a, b, c, d] = first;
        let middle = (points[a] + points[b] + points[c] + points[d]) * (1.0 / 4.0);
        let mut wrap = Self { points, triangles: vec![], outermost };
        for (corners, across) in
            [([c, d, b], [2, 3, 1]), ([d, c, a], [3, 2, 0]), ([a, b, d], [0, 1, 3]), ([b, a, c], [1, 0, 2])]
        {
            let index = wrap.add(corners);
            wrap.at(index).across = across;
        }
        let mut used = vec![false; points.len()];
        for corner in first {
            used[corner] = true;
        }
        for index in 0..4 {
            wrap.measure(index, None)?;
        }
        for _ in 4..MOST_CORNERS {
            let Some(corner) = wrap.next_corner(tolerance) else { break };
            used[corner] = true;
            wrap.reach(corner, middle, tolerance);
            for index in (0..wrap.triangles.len()).rev() {
                match &wrap.triangles[index] {
                    None => {}
                    Some(triangle) if triangle.highest.is_some() => break,
                    Some(_) => wrap.measure(index, Some(&used))?,
                }
            }
        }
        Some(wrap)
    }

    fn at(&mut self, index: usize) -> &mut Triangle {
        self.triangles[index].as_mut().expect("a triangle that is still there")
    }

    fn add(&mut self, corners: [usize; 3]) -> usize {
        self.triangles.push(Some(Triangle { corners, across: [usize::MAX; 3], highest: None, rise: 0.0 }));
        self.triangles.len() - 1
    }

    fn measure(&mut self, index: usize, used: Option<&[bool]>) -> Option<()> {
        let points = self.points;
        let triangle = self.at(index);
        let normal = triangle.normal(points);
        let foot = points[triangle.corners[0]];
        let highest = self.outermost.along(normal)?;
        if used.is_none_or(|used| !used[highest]) {
            let triangle = self.at(index);
            triangle.highest = Some(highest);
            triangle.rise = normal.dot(points[highest] - foot);
        }
        Some(())
    }

    fn next_corner(&self, tolerance: f32) -> Option<usize> {
        let steepest =
            self.triangles.iter().flatten().reduce(|best, next| if best.rise < next.rise { next } else { best });
        steepest.filter(|triangle| triangle.rise > tolerance)?.highest
    }

    fn reach(&mut self, corner: usize, middle: Vec3, tolerance: f32) {
        let points = self.points;
        let slight = 0.01 * tolerance;
        let least_area = tolerance * tolerance * 0.1;
        for index in (0..self.triangles.len()).rev() {
            if self.triangles[index].as_ref().is_some_and(|it| it.is_below(points, points[corner], slight)) {
                self.extrude(index, corner);
            }
        }
        let mut index = self.triangles.len();
        while index > 0 {
            index -= 1;
            let Some(triangle) = &self.triangles[index] else { continue };
            if !triangle.has(corner) {
                break;
            }
            if triangle.is_below(points, middle, slight) || triangle.doubled_area(points).magnitude() < least_area {
                self.extrude(triangle.across[0], corner);
                index = self.triangles.len();
            }
        }
    }

    fn extrude(&mut self, index: usize, corner: usize) {
        let Triangle { corners: [a, b, c], across: [facing_a, facing_b, facing_c], .. } = *self.at(index);
        let first = self.triangles.len();
        let sides = [(facing_a, b, c), (facing_b, c, a), (facing_c, a, b)];
        for (side, (beyond, from, to)) in sides.into_iter().enumerate() {
            let new = self.add([corner, from, to]);
            self.at(new).across = [beyond, first + (side + 1) % 3, first + (side + 2) % 3];
            self.link(beyond, from, to, new);
        }
        for new in first..first + 3 {
            let beyond = self.at(new).across[0];
            if self.at(beyond).has(corner) {
                self.cancel(new, beyond);
            }
        }
        self.triangles[index] = None;
    }

    fn link(&mut self, triangle: usize, a: usize, b: usize, to: usize) {
        let triangle = self.at(triangle);
        let side = triangle.side(a, b);
        triangle.across[side] = to;
    }

    fn beyond(&mut self, triangle: usize, a: usize, b: usize) -> usize {
        let triangle = self.at(triangle);
        triangle.across[triangle.side(a, b)]
    }

    fn cancel(&mut self, one: usize, other: usize) {
        for side in 0..3 {
            let corners = self.at(one).corners;
            let (a, b) = (corners[(side + 1) % 3], corners[(side + 2) % 3]);
            let (past_one, past_other) = (self.beyond(one, a, b), self.beyond(other, a, b));
            self.link(past_one, a, b, past_other);
            let (past_one, past_other) = (self.beyond(one, a, b), self.beyond(other, a, b));
            self.link(past_other, a, b, past_one);
        }
        self.triangles[one] = None;
        self.triangles[other] = None;
    }
}

struct Outermost<'a> {
    points: &'a [Vec3],
    sure: Vec<bool>,
}

impl Outermost<'_> {
    fn along(&mut self, direction: Vec3) -> Option<usize> {
        let mut skipped = vec![false; self.points.len()];
        loop {
            let found = self.farthest(direction, &skipped)?;
            if self.sure[found] || self.stays_when_tilted(found, direction, &skipped)? {
                self.sure[found] = true;
                return Some(found);
            }
            skipped[found] = true;
        }
    }

    fn farthest(&self, direction: Vec3, skipped: &[bool]) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (index, point) in self.points.iter().enumerate().filter(|(index, _)| !skipped[*index]) {
            let along = point.dot(direction);
            if best.is_none_or(|(_, most)| along > most) {
                best = Some((index, along));
            }
        }
        best.map(|(index, _)| index)
    }

    fn stays_when_tilted(&self, found: usize, direction: Vec3, skipped: &[bool]) -> Option<bool> {
        const TILT: f32 = 0.025;
        let aside = square_to(direction);
        let up = aside.cross(direction);
        let tilted = |degrees: f32| {
            let (sine, cosine) = ((degrees * RADIANS_PER_DEGREE).sin(), (degrees * RADIANS_PER_DEGREE).cos());
            self.farthest(direction + (aside * sine + up * cosine) * TILT, skipped)
        };
        let mut before = None;
        for eighth in 0..=8_u8 {
            let degrees = f32::from(eighth) * 45.0;
            let next = tilted(degrees)?;
            if before == Some(found) && next == found {
                return Some(true);
            }
            if let Some(start) = before.filter(|before| *before != next) {
                let mut last = start;
                for step in 0..=8_u8 {
                    let between = tilted(degrees - 40.0 + f32::from(step) * 5.0)?;
                    if last == found && between == found {
                        return Some(true);
                    }
                    last = between;
                }
            }
            before = Some(next);
        }
        Some(false)
    }
}

fn square_to(v: Vec3) -> Vec3 {
    let (a, b) = (v.cross(vec3(0.0, 0.0, 1.0)), v.cross(vec3(0.0, 1.0, 0.0)));
    unit(if a.magnitude_squared() > b.magnitude_squared() { a } else { b })
}

fn first_four(outermost: &mut Outermost, size: Vec3) -> Option<[usize; 4]> {
    let points = outermost.points;
    let slanted = [vec3(1.0, 0.02, 0.01), vec3(-0.02, 1.0, -0.01), vec3(0.01, 0.02, 1.0)];
    let longest = if size.z > size.x && size.z > size.y { 2 } else { usize::from(size.y > size.x && size.y > size.z) };
    let [along, second, third] = [0, 1, 2].map(|next| slanted[(longest + next) % 3]);
    let a = outermost.along(along)?;
    let b = outermost.along(-along)?;
    let line = points[a] - points[b];
    if a == b || line == Vec3::ZERO {
        return None;
    }
    let (aside, up) = (second.cross(line), third.cross(line));
    let aside = unit(if aside.magnitude_squared() > up.magnitude_squared() { aside } else { up });
    let mut c = outermost.along(aside)?;
    if [a, b].contains(&c) {
        c = outermost.along(-aside)?;
    }
    if [a, b].contains(&c) {
        return None;
    }
    let up = unit((points[c] - points[a]).cross(line));
    let mut d = outermost.along(up)?;
    if [a, b, c].contains(&d) || !has_volume([a, b, c, d].map(|corner| points[corner])) {
        d = outermost.along(-up)?;
    }
    if [a, b, c].contains(&d) {
        return None;
    }
    let turned = (points[d] - points[a]).dot((points[b] - points[a]).cross(points[c] - points[a])) < 0.0;
    Some(if turned { [a, b, d, c] } else { [a, b, c, d] })
}

fn has_volume([a, b, c, d]: [Vec3; 4]) -> bool {
    let normal = (b - a).cross(c - a);
    normal.magnitude() >= LEAST_VOLUME && unit(normal).dot(d - a).abs() > LEAST_VOLUME
}
