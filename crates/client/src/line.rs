use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::figure::Outline;

const POINTS_ARE_ONE_WITHIN_SQUARED: f32 = 1e-6;

/// `LineRenderer` and `TrailRenderer` build their strips like this, seen from the camera, whose right is against z.
pub struct Line<'a> {
    pub points: &'a [Vec3],
    pub corner_vertices: i32,
    pub cap_vertices: i32,
}

struct Shape {
    points: Vec<Vec2>,
    distances: Vec<f32>,
    sides: Vec<Vec2>,
    miters: Vec<Vec2>,
    whole: f32,
}

fn across([first, second]: [Vec2; 2]) -> [(Vec2, f32); 2] {
    [(first, 1.0), (second, 0.0)]
}

fn crossing(first: Vec2, second: Vec2) -> Vec2 {
    const STEEPEST: f32 = 100_000.0;
    const PARALLEL_WITHIN: f32 = 1e-5;
    const COUNTS_FULLY_FROM: f32 = 1.0 / 50.0;
    const LONGEST: f32 = 4.0;
    let slope = |side: Vec2| match side.x / -side.y {
        nowhere if nowhere.is_nan() => -STEEPEST,
        slope => slope.clamp(-STEEPEST, STEEPEST),
    };
    let slopes = [slope(first), slope(second)];
    let heights = [first.y - slopes[0] * first.x, second.y - slopes[1] * second.x];
    if (slopes[0] - slopes[1]).abs() < PARALLEL_WITHIN {
        return first;
    }
    let along = (heights[1] - heights[0]) / (slopes[0] - slopes[1]);
    let met = Vec2::new(along, slopes[0] * along + heights[0]);
    let share = |apart: Vec2| (apart.length_squared() / COUNTS_FULLY_FROM).clamp(0.0, 1.0);
    let found = first + (met - first) * share(first - second).min(share(first + second));
    if found.length_squared() > LONGEST * LONGEST { found.normalize() * LONGEST } else { found }
}

impl Shape {
    fn of(points: &[Vec3]) -> Self {
        let points: Vec<Vec3> = points.iter().map(|point| Vec3::new(-point.z, point.y, point.x)).collect();
        let is_long = |way: Vec3| way.length_squared() >= POINTS_ARE_ONE_WITHIN_SQUARED;
        let (mut distances, mut sides) = (Vec::with_capacity(points.len()), Vec::with_capacity(points.len()));
        let mut last = Vec3::X;
        for index in 0..points.len() {
            let to = index.max(1);
            let way = points[to - 1] - points[to];
            distances.push(if index > 0 { way.length() } else { 0.0 });
            let next = points.get(to + 1).map_or(Vec3::ZERO, |next| points[to] - *next);
            last = [way, next].into_iter().find(|way| is_long(*way)).unwrap_or(last);
            sides.push(Vec2::new(-last.y, last.x).normalize_or_zero());
        }
        let miters = sides[1..].windows(2).map(|pair| crossing(-pair[0], -pair[1])).collect();
        let whole = distances.iter().sum::<f32>().max(POINTS_ARE_ONE_WITHIN_SQUARED);
        let points = points.into_iter().map(Vec3::truncate).collect();
        Self { points, distances, sides, miters, whole }
    }

    fn miter(&self, index: usize, half: f32) -> Vec2 {
        let own = self.miters[index - 1];
        let middle = |one: Vec2, other: Vec2| one + (other - one) * 0.5;
        if self.distances[index + 1] < half && index < self.points.len() - 2 {
            middle(own, self.miters[index])
        } else if self.distances[index] < half && index > 1 {
            middle(self.miters[index - 2], own)
        } else {
            own
        }
    }

    fn corner(&self, index: usize, half: f32, vertices: i32, strip: &mut Vec<(Vec2, f32)>) {
        let [from, to] = [self.sides[index], self.sides[index + 1]].map(|side| side.y.atan2(side.x));
        let turn = match to - from {
            turn if turn < -PI => turn + TAU,
            turn if turn > PI => turn - TAU,
            turn => turn,
        };
        let bends_to = if turn < 0.0 { -1.0 } else { 1.0 };
        let inside = self.points[index] + self.miters[index - 1] * half * bends_to;
        for step in 0..=vertices {
            let side = Vec2::from_angle(turn / vertices as f32 * step as f32).rotate(self.sides[index]);
            let pair = [inside, inside + side * 2.0 * half * bends_to];
            strip.extend(across(if bends_to < 0.0 { [pair[1], pair[0]] } else { pair }));
        }
    }

    fn cap(&self, index: usize, half: f32, vertices: i32, strip: &mut Vec<(Vec2, f32)>) {
        let (center, is_the_end) = (self.points[index], index > 0);
        let steps = vertices + 1;
        let turn = if is_the_end { PI } else { -PI } / steps as f32;
        for step in 0..=steps {
            let rim = center + Vec2::from_angle(turn * step as f32).rotate(self.sides[index]) * half;
            let (center, rim) = ((center, 0.5), (rim, step as f32 / steps as f32));
            strip.extend(if is_the_end { [center, rim] } else { [rim, center] });
        }
    }
}

impl Line<'_> {
    pub fn outline(&self, half_width: impl Fn(f32) -> f32) -> Outline {
        if self.points.len() < 2 {
            return Outline::default();
        }
        let shape = Shape::of(self.points);
        let end = shape.points.len() - 1;
        let mut strip = Vec::new();
        let mut shares = Vec::new();
        let mut gone = 0.0;
        for (index, point) in shape.points.iter().enumerate() {
            shares.resize(strip.len(), (gone / shape.whole).clamp(0.0, 1.0));
            gone += shape.distances[index];
            let half = half_width((gone / shape.whole).clamp(0.0, 1.0));
            if (1..end).contains(&index) {
                if self.corner_vertices > 0 {
                    shape.corner(index, half, self.corner_vertices, &mut strip);
                } else {
                    let miter = shape.miter(index, half) * half;
                    strip.extend(across([*point + miter, *point - miter]));
                }
                continue;
            }
            if index == 0 && self.cap_vertices > 0 {
                shape.cap(index, half, self.cap_vertices, &mut strip);
            }
            let side = shape.sides[(index + 1).min(end)] * half;
            strip.extend(across([*point - side, *point + side]));
            if index == end && self.cap_vertices > 0 {
                shape.cap(index, half, self.cap_vertices, &mut strip);
            }
        }
        shares.resize(strip.len(), (gone / shape.whole).clamp(0.0, 1.0));
        let corners: Vec<Vec2> = strip.iter().map(|(corner, _)| Vec2::new(-corner.x, corner.y)).collect();
        let places_in_the_texture =
            shares.iter().zip(&strip).map(|(share, (_, side))| Vec2::new(*share, *side)).collect();
        let facing_one_way =
            |last: u32| if last.is_multiple_of(2) { [last - 1, last - 2, last] } else { [last - 2, last - 1, last] };
        let triangles = (2..corners.len() as u32).map(facing_one_way).collect();
        let low = self.points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let high = self.points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
        let middle = (low + high) / 2.0;
        Outline { corners, places_in_the_texture, triangles, middle: Vec2::new(middle.z, middle.y) }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};

    use super::Line;
    use crate::figure::Outline;

    fn turned_areas(outline: &Outline) -> impl Iterator<Item = f32> {
        outline.triangles.iter().map(|triangle| {
            let [a, b, c] = triangle.map(|corner| outline.corners[corner as usize]);
            (b - a).perp_dot(c - a) / 2.0
        })
    }

    fn flat<const N: usize>(points: [Vec2; N]) -> [Vec3; N] {
        points.map(|point| Vec3::new(0.0, point.y, point.x))
    }

    fn area(outline: &Outline) -> f32 {
        turned_areas(outline).map(f32::abs).sum()
    }

    fn reach(outline: &Outline, toward: Vec2) -> f32 {
        outline.corners.iter().map(|corner| corner.dot(toward)).fold(f32::MIN, f32::max)
    }

    #[test]
    fn a_straight_line_is_as_wide_as_its_curve_and_has_round_ends() {
        let points = flat([Vec2::ZERO, Vec2::X * 4.0]);
        let flat = Line { points: &points, corner_vertices: 0, cap_vertices: 0 }.outline(|way| 0.5 + way / 2.0);
        assert!((area(&flat) - 6.0).abs() < 1e-4, "{}", area(&flat));
        assert!((reach(&flat, Vec2::X) - 4.0).abs() < 1e-5 && (reach(&flat, Vec2::Y) - 1.0).abs() < 1e-5);
        let round = Line { points: &points, corner_vertices: 0, cap_vertices: 9 }.outline(|way| 0.5 + way / 2.0);
        assert!((reach(&round, Vec2::NEG_X) - 0.5).abs() < 1e-2 && (reach(&round, Vec2::X) - 5.0).abs() < 1e-2);
    }

    #[test]
    fn a_picture_runs_along_the_whole_line_and_from_one_side_to_the_other() {
        let points = flat([Vec2::ZERO, Vec2::X, Vec2::X * 4.0]);
        let places = |cap_vertices| {
            let line = Line { points: &points, corner_vertices: 0, cap_vertices }.outline(|_| 0.5);
            assert_eq!(line.corners.len(), line.places_in_the_texture.len());
            line.places_in_the_texture.iter().map(|at| [at.x, at.y]).collect::<Vec<_>>()
        };
        let flat = [[0.0, 1.0], [0.0, 0.0], [0.25, 1.0], [0.25, 0.0], [1.0, 1.0], [1.0, 0.0]];
        assert_eq!(places(0), flat);
        let round_start = [[0.0, 0.0], [0.0, 0.5], [0.0, 0.5], [0.0, 0.5], [0.0, 1.0], [0.0, 0.5]];
        assert_eq!(places(1)[..6], round_start);
    }

    #[test]
    fn a_bend_turns_around_its_inner_corner() {
        let points = flat([Vec2::ZERO, Vec2::X * 4.0, Vec2::new(4.0, 4.0)]);
        let bent = |corner_vertices| Line { points: &points, corner_vertices, cap_vertices: 0 }.outline(|_| 0.5);
        let (sharp, smooth) = (bent(0), bent(8));
        assert!((reach(&sharp, Vec2::new(1.0, -1.0)) - 5.0).abs() < 1e-4, "a miter reaches the outer corner");
        let inside = Vec2::new(3.5, 0.5);
        let farthest = smooth.corners.iter().map(|corner| corner.distance(inside)).filter(|away| *away < 1.5);
        assert!((farthest.fold(0.0, f32::max) - 1.0).abs() < 1e-4, "the rim lies one width around the inner corner");
    }

    #[test]
    fn a_material_that_shows_one_side_shows_the_whole_line() {
        let points = flat([Vec2::ZERO, Vec2::X * 4.0, Vec2::new(8.0, 1.0), Vec2::new(12.0, -1.0)]);
        let line = Line { points: &points, corner_vertices: 4, cap_vertices: 9 }.outline(|_| 0.5);
        assert!(turned_areas(&line).all(|area| area > -1e-6), "{:?}", turned_areas(&line).collect::<Vec<_>>());
    }

    #[test]
    fn points_at_one_place_do_no_harm() {
        let points = flat([Vec2::ONE; 3]);
        let outline = Line { points: &points, corner_vertices: 4, cap_vertices: 4 }.outline(|_| 0.1);
        assert!(outline.corners.iter().all(|corner| corner.is_finite()));
    }
    #[test]
    fn a_stretch_into_the_depth_counts_for_the_width_and_has_none_itself() {
        let points = [Vec3::ZERO, Vec3::Z * 3.0, Vec3::Z * 3.0 + Vec3::X];
        for corner_vertices in [0, 3] {
            let outline = Line { points: &points, corner_vertices, cap_vertices: 3 }.outline(|way| 1.0 - way);
            assert!(outline.corners.iter().all(|corner| corner.is_finite()));
            assert!((reach(&outline, Vec2::Y) - 1.0).abs() < 1e-5);
            let before_the_depth = outline.corners.iter().filter(|corner| (corner.x - 3.0).abs() < 1e-5);
            let widest = before_the_depth.map(|corner| corner.y.abs()).fold(0.0, f32::max);
            assert!((0.2..0.6).contains(&widest), "{widest}");
        }
    }
}
