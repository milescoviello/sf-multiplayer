use glam::{Mat4, Vec2, Vec3};
use sf_maps::{Curve, evaluate};
use sf_physics::unity::{TURNS_PER_RADIAN, reciprocal, reciprocal_root, wave};

use crate::figure::Outline;

const POINTS_ARE_ONE_WITHIN_SQUARED: f32 = 1e-6;
const LEFT: f32 = 1.0;
const RIGHT: f32 = 0.0;

type Pair = [f32; 2];

pub struct CameraMatrices {
    camera_from_world: [f32; 16],
    world_from_camera: [f32; 16],
}

/// The engine builds its strips where the camera sees them and takes them back into the world with the inverse of its
/// matrix, which moves them by a few last digits. Sums are in the order of the engine.
pub struct Line<'a> {
    pub points: &'a [Vec3],
    pub corner_vertices: i32,
    pub cap_vertices: i32,
}

pub struct Stroke<'a> {
    pub material: Option<usize>,
    pub points: Vec<Vec3>,
    pub corner_vertices: i32,
    pub cap_vertices: i32,
    pub width: f32,
    pub width_along: &'a Curve,
}

struct LineData {
    points: Vec<[f32; 3]>,
    distances: Vec<f32>,
    sides: Vec<Pair>,
    miters: Vec<Pair>,
    whole: f32,
}

struct Strip<'a> {
    camera: &'a CameraMatrices,
    corners: Vec<Vec3>,
    across: Vec<f32>,
}

fn through(matrix: &[f32; 16], [x, y, z]: [f32; 3], row: usize) -> f32 {
    (z * matrix[8 + row] + matrix[12 + row]) + (y * matrix[4 + row] + x * matrix[row])
}

fn each(make: impl Fn(usize) -> f32) -> Pair {
    [make(0), make(1)]
}

/// `InvertMatrix4x4_General3D` of the engine: another order of the same products ends in other last digits.
fn inverse(own: &[f32; 16]) -> [f32; 16] {
    let m = |row: usize, column: usize| own[column * 4 + row];
    let products = [
        m(0, 0) * m(1, 1) * m(2, 2),
        m(1, 0) * m(2, 1) * m(0, 2),
        m(2, 0) * m(0, 1) * m(1, 2),
        -(m(2, 0) * m(1, 1) * m(0, 2)),
        -(m(0, 1) * m(1, 0) * m(2, 2)),
        -(m(2, 1) * m(0, 0) * m(1, 2)),
    ];
    let sum =
        |is_negative: bool| products.iter().filter(|own| (**own < 0.0) == is_negative).fold(0.0, |sum, own| sum + own);
    let share = 1.0 / (sum(true) + sum(false));
    let side = |a: f32, b: f32| (a - b) * share;
    let first = [
        side(m(2, 2) * m(1, 1), m(1, 2) * m(2, 1)),
        -side(m(2, 2) * m(1, 0), m(1, 2) * m(2, 0)),
        side(m(1, 0) * m(2, 1), m(2, 0) * m(1, 1)),
    ];
    let second = [
        -side(m(2, 2) * m(0, 1), m(2, 1) * m(0, 2)),
        side(m(2, 2) * m(0, 0), m(2, 0) * m(0, 2)),
        -side(m(2, 1) * m(0, 0), m(2, 0) * m(0, 1)),
    ];
    let third = [
        side(m(1, 2) * m(0, 1), m(0, 2) * m(1, 1)),
        -side(m(1, 2) * m(0, 0), m(1, 0) * m(0, 2)),
        side(m(0, 0) * m(1, 1), m(1, 0) * m(0, 1)),
    ];
    let place = |row: usize| -((m(1, 3) * second[row] + first[row] * m(0, 3)) + m(2, 3) * third[row]);
    let [first, second, third] = [first, second, third].map(|[x, y, z]| [x, y, z, 0.0]);
    let last = [place(0), place(1), place(2), 1.0];
    let mut all = [0.0; 16];
    all.as_chunks_mut::<4>().0.copy_from_slice(&[first, second, third, last]);
    all
}

impl From<Mat4> for CameraMatrices {
    fn from(camera_from_world: Mat4) -> Self {
        let camera_from_world = camera_from_world.to_cols_array();
        Self { world_from_camera: inverse(&camera_from_world), camera_from_world }
    }
}

fn line_intersection(a: Pair, b: Pair) -> Pair {
    const STEEPEST: f32 = 100_000.0;
    const PARALLEL_WITHIN: f32 = 1e-5;
    const COUNTS_FULLY_PER: f32 = 50.0;
    const LONGEST: f32 = 4.0;
    let slope = |slope: f32| if slope.is_nan() { -STEEPEST } else { slope.clamp(-STEEPEST, STEEPEST) };
    let slopes = [slope(a[0] / -a[1]), slope(-b[0] / b[1])];
    let heights = [a[1] - slopes[0] * a[0], b[1] - slopes[1] * b[0]];
    let apart = slopes[0] - slopes[1];
    let mut met = a;
    if apart.abs() >= PARALLEL_WITHIN {
        let along = (heights[1] - heights[0]) / apart;
        let there = [along, slopes[0] * along + heights[0]];
        let share = |way: Pair| ((way[1] * way[1] + way[0] * way[0]) * COUNTS_FULLY_PER).clamp(0.0, 1.0);
        let share = share(each(|axis| a[axis] - b[axis])).min(share(each(|axis| b[axis] + a[axis])));
        met = each(|axis| share * (there[axis] - a[axis]) + a[axis]);
    }
    let square = met[1] * met[1] + met[0] * met[0];
    if square > LONGEST * LONGEST { met.map(|part| reciprocal_root(square) * part * LONGEST) } else { met }
}

impl LineData {
    fn store(points: &[Vec3], camera: &CameraMatrices) -> Self {
        let seen = |point: &Vec3| [0, 1, 2].map(|row| through(&camera.camera_from_world, point.to_array(), row));
        let points: Vec<[f32; 3]> = points.iter().map(seen).collect();
        let between =
            |from: usize, to: usize| -> [f32; 3] { std::array::from_fn(|axis| points[from][axis] - points[to][axis]) };
        let square = |[x, y, z]: [f32; 3]| z * z + (y * y + x * x);
        let (mut distances, mut sides) = (Vec::with_capacity(points.len()), Vec::with_capacity(points.len()));
        let (mut whole, mut last) = (0.0, [1.0, 0.0, 0.0]);
        for (index, point) in points.iter().enumerate() {
            let to = index.max(1);
            let mut way = between(to - 1, to);
            let distance = if index > 0 { square(way).sqrt() } else { 0.0 };
            distances.push(distance);
            whole += distance;
            if square(way) < POINTS_ARE_ONE_WITHIN_SQUARED && to + 1 < points.len() {
                way = between(to, to + 1);
            }
            if square(way) >= POINTS_ARE_ONE_WITHIN_SQUARED {
                last = way;
            }
            sides.push(side(*point, last));
        }
        let turned = |side: Pair| side.map(|part| -part);
        let miters = sides[1..].windows(2).map(|pair| line_intersection(turned(pair[0]), turned(pair[1]))).collect();
        Self { points, distances, sides, miters, whole: whole.max(POINTS_ARE_ONE_WITHIN_SQUARED) }
    }

    fn miter(&self, index: usize, half: f32) -> Pair {
        let own = self.miters[index - 1];
        let middle = |one: Pair, other: Pair| each(|axis| (other[axis] - one[axis]) * 0.5 + one[axis]);
        if self.distances[index + 1] < half && index < self.points.len() - 2 {
            middle(own, self.miters[index])
        } else if self.distances[index] < half && index > 1 {
            middle(self.miters[index - 2], own)
        } else {
            own
        }
    }
}

fn side(point: [f32; 3], [x, y, z]: [f32; 3]) -> Pair {
    const LEAST: f32 = 0.01;
    let toward = point.map(|part| part.abs().max(LEAST).copysign(part));
    let across = [toward[1] * z - y * toward[2], toward[2] * x - z * toward[0]];
    let share = reciprocal_root(across[1] * across[1] + across[0] * across[0]);
    across.map(|part| share * part)
}

fn angle([x, y]: Pair) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI};
    const SERIES: [u32; 7] =
        [0x3f7f_fff7, 0xbeaa_a1a8, 0x3e4b_9639, 0xbe0a_1c0f, 0x3dab_c4bf, 0xbd17_9b18, 0x3c00_d1c0];
    let steepness = (y / x).abs();
    let is_steep = steepness > 1.0;
    let ratio = match steepness {
        f32::INFINITY => 0.0,
        steepness if is_steep => reciprocal(steepness),
        steepness => steepness,
    };
    let square = ratio * ratio;
    let [first, second, rest @ ..] = SERIES.map(f32::from_bits);
    let (mut sum, mut power) = (square * second + first, square);
    for factor in rest {
        power *= square;
        sum += power * factor;
    }
    let turned = ratio * sum;
    let upward = if is_steep { FRAC_PI_2 - turned } else { turned };
    let own = if x.is_sign_negative() { PI - upward } else { upward };
    if y.is_sign_negative() { -own } else { own }
}

impl Strip<'_> {
    fn add(&mut self, [x, y]: Pair, depth: f32, across: f32) {
        self.corners.push([0, 1, 2].map(|row| through(&self.camera.world_from_camera, [x, y, depth], row)).into());
        self.across.push(across);
    }

    fn add_corner(&mut self, data: &LineData, index: usize, half: f32, vertices: i32) {
        use std::f32::consts::{PI, TAU};
        let (own, [x, y, depth]) = (data.sides[index], data.points[index]);
        let turn = match angle(data.sides[index + 1]) - angle(own) {
            turn if turn < -PI => turn + TAU,
            turn => turn,
        };
        let turn = if turn > PI { turn - TAU } else { turn };
        let step = reciprocal(vertices as f32) * turn;
        let bends_to = if turn.is_sign_negative() == (depth > 0.0) { -1.0 } else { 1.0 };
        let miter = data.miters[index - 1];
        let inside = [miter[0] * bends_to * half + x, miter[1] * bends_to * half + y];
        let across = bends_to * (2.0 * half);
        let mut turned = 0.0;
        for _ in 0..=vertices {
            let rim = turned_by(turned, own).map(|part| part * across);
            let rim = each(|axis| rim[axis] + inside[axis]);
            turned += step;
            let [left, right] = if across < 0.0 { [rim, inside] } else { [inside, rim] };
            self.add(left, depth, LEFT);
            self.add(right, depth, RIGHT);
        }
    }

    fn add_cap(&mut self, data: &LineData, index: usize, half: f32, vertices: i32) {
        use std::f32::consts::PI;
        const MIDDLE: f32 = 0.5;
        let (own, [x, y, depth]) = (data.sides[index], data.points[index]);
        let is_the_end = (index > 0) != (depth > 0.0);
        let share = reciprocal((vertices + 1) as f32);
        let step = if is_the_end { -share } else { share } * PI;
        let mut turned = 0.0;
        for number in 0..=vertices + 1 {
            let rim = turned_by(turned, own).map(|part| part * half);
            let rim = [rim[0] + x, rim[1] + y];
            turned += step;
            let along_the_rim = number as f32 * share;
            if is_the_end {
                self.add([x, y], depth, MIDDLE);
            }
            self.add(rim, depth, along_the_rim);
            if !is_the_end {
                self.add([x, y], depth, MIDDLE);
            }
        }
    }
}

fn turned_by(radians: f32, [x, y]: Pair) -> Pair {
    let turns = radians * TURNS_PER_RADIAN;
    let (sine, cosine) = (wave(turns + -0.25), wave(turns));
    [cosine * x - sine * y, sine * x + cosine * y]
}

impl Stroke<'_> {
    pub fn outline(&self, camera: &CameraMatrices) -> Outline {
        let Self { corner_vertices, cap_vertices, .. } = *self;
        let line = Line { points: &self.points, corner_vertices, cap_vertices };
        line.outline(camera, |along| evaluate(self.width_along, along) * self.width)
    }
}

impl Line<'_> {
    pub fn outline(&self, camera: &CameraMatrices, width: impl Fn(f32) -> f32) -> Outline {
        if self.points.len() < 2 {
            return Outline::default();
        }
        let data = LineData::store(self.points, camera);
        let end = data.points.len() - 1;
        let share_of_a_unit = reciprocal(data.whole);
        let mut strip = Strip { camera, corners: vec![], across: vec![] };
        let mut along = Vec::new();
        let mut gone = 0.0;
        for (index, [x, y, depth]) in data.points.iter().copied().enumerate() {
            gone += data.distances[index];
            let share = gone * share_of_a_unit;
            let half = width(share.clamp(0.0, 1.0)) * 0.5;
            if (1..end).contains(&index) && self.corner_vertices > 0 {
                strip.add_corner(&data, index, half, self.corner_vertices);
            } else if (1..end).contains(&index) {
                let [across, up] = data.miter(index, half).map(|part| part * half);
                strip.add([across + x, up + y], depth, LEFT);
                strip.add([x - across, y - up], depth, RIGHT);
            } else {
                if index == 0 && self.cap_vertices > 0 {
                    strip.add_cap(&data, index, half, self.cap_vertices);
                }
                let [across, up] = data.sides[(index + 1).min(end)].map(|part| part * half);
                strip.add([x - across, y - up], depth, LEFT);
                strip.add([across + x, up + y], depth, RIGHT);
                if index == end && self.cap_vertices > 0 {
                    strip.add_cap(&data, index, half, self.cap_vertices);
                }
            }
            along.resize(strip.corners.len(), share);
        }
        let Strip { corners, across, .. } = strip;
        let places_in_the_texture =
            along.into_iter().zip(across).map(|(along, across)| Vec2::new(along, across)).collect();
        let facing_one_way =
            |last: u32| if last.is_multiple_of(2) { [last - 2, last - 1, last] } else { [last - 1, last - 2, last] };
        let triangles = (2..corners.len() as u32).map(facing_one_way).collect();
        let low = self.points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let high = self.points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
        Outline { corners, places_in_the_texture, triangles, middle: (low + high) / 2.0 }
    }
}
#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};

    use super::{CameraMatrices, Line, through};
    use crate::figure::Outline;
    use crate::view::View;

    fn camera() -> CameraMatrices {
        View::default().camera_matrices()
    }

    fn seen(outline: &Outline) -> Vec<Vec2> {
        outline.corners.iter().map(|corner| Vec2::new(corner.z, corner.y)).collect()
    }

    fn turned_areas(outline: &Outline) -> impl Iterator<Item = f32> {
        let corners = seen(outline);
        outline.triangles.iter().map(move |triangle| {
            let [a, b, c] = triangle.map(|corner| corners[corner as usize]);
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
        seen(outline).iter().map(|corner| corner.dot(toward)).fold(f32::MIN, f32::max)
    }

    #[test]
    fn a_straight_line_is_as_wide_as_its_curve_and_has_round_ends() {
        let points = flat([Vec2::ZERO, Vec2::X * 4.0]);
        let flat = Line { points: &points, corner_vertices: 0, cap_vertices: 0 }.outline(&camera(), |way| 1.0 + way);
        assert!((area(&flat) - 6.0).abs() < 1e-4, "{}", area(&flat));
        assert!((reach(&flat, Vec2::X) - 4.0).abs() < 1e-5 && (reach(&flat, Vec2::Y) - 1.0).abs() < 1e-5);
        let round = Line { points: &points, corner_vertices: 0, cap_vertices: 9 }.outline(&camera(), |way| 1.0 + way);
        assert!((reach(&round, Vec2::NEG_X) - 0.5).abs() < 1e-2 && (reach(&round, Vec2::X) - 5.0).abs() < 1e-2);
    }

    #[test]
    fn a_picture_runs_along_the_whole_line_and_from_one_side_to_the_other() {
        let points = flat([Vec2::ZERO, Vec2::X, Vec2::X * 4.0]);
        let places = |cap_vertices| {
            let line = Line { points: &points, corner_vertices: 0, cap_vertices }.outline(&camera(), |_| 1.0);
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
        let bent =
            |corner_vertices| Line { points: &points, corner_vertices, cap_vertices: 0 }.outline(&camera(), |_| 1.0);
        let (sharp, smooth) = (bent(0), bent(8));
        assert!((reach(&sharp, Vec2::new(1.0, -1.0)) - 5.0).abs() < 1e-4, "a miter reaches the outer corner");
        let inside = Vec2::new(3.5, 0.5);
        let farthest = seen(&smooth).into_iter().map(|corner| corner.distance(inside)).filter(|away| *away < 1.5);
        assert!((farthest.fold(0.0, f32::max) - 1.0).abs() < 1e-4, "the rim lies one width around the inner corner");
    }

    #[test]
    fn a_material_that_shows_one_side_shows_the_whole_line() {
        let points = flat([Vec2::ZERO, Vec2::X * 4.0, Vec2::new(8.0, 1.0), Vec2::new(12.0, -1.0)]);
        let line = Line { points: &points, corner_vertices: 4, cap_vertices: 9 }.outline(&camera(), |_| 1.0);
        assert!(turned_areas(&line).all(|area| area > -1e-6), "{:?}", turned_areas(&line).collect::<Vec<_>>());
    }

    #[test]
    fn points_at_one_place_do_no_harm() {
        let points = flat([Vec2::ONE; 3]);
        let outline = Line { points: &points, corner_vertices: 4, cap_vertices: 4 }.outline(&camera(), |_| 0.2);
        assert!(outline.corners.iter().all(|corner| corner.is_finite()));
    }
    #[test]
    fn a_stretch_into_the_depth_counts_for_the_width() {
        let points = [Vec3::ZERO, Vec3::Z * 3.0, Vec3::Z * 3.0 + Vec3::X];
        let outline = |corner_vertices| {
            let line = Line { points: &points, corner_vertices, cap_vertices: 3 };
            line.outline(&camera(), |way| 2.0 - 2.0 * way)
        };
        assert!(outline(3).corners.iter().all(|corner| corner.is_finite()));
        let sharp = outline(0);
        assert!((reach(&sharp, Vec2::Y) - 1.0).abs() < 1e-5);
        let in_the_depth = sharp.corners.iter().filter(|corner| (corner.x - 1.0).abs() < 1e-5);
        assert!(in_the_depth.clone().count() > 1 && in_the_depth.clone().all(|corner| (corner.z - 3.0).abs() < 1e-5));
        let before_the_depth = sharp.corners.iter().filter(|corner| (corner.z - 3.0).abs() < 0.1);
        let widest = before_the_depth.map(|corner| corner.y.abs()).fold(0.0, f32::max);
        assert!((widest - 0.25).abs() < 1e-3, "{widest}");
    }

    #[test]
    fn the_inverse_of_the_camera_takes_back_what_it_sees() {
        let view = View { center: Vec2::new(1.5, -2.25), ..View::default() };
        let CameraMatrices { camera_from_world, world_from_camera } = view.camera_matrices();
        let seen = [0, 1, 2].map(|row| through(&camera_from_world, [0.5, 3.0, -7.0], row));
        assert!(Vec3::from(seen).abs_diff_eq(Vec3::new(5.5, 5.25, -10.5), 1e-5), "{seen:?}");
        let back = [0, 1, 2].map(|row| through(&world_from_camera, seen, row));
        assert!(Vec3::from(back).abs_diff_eq(Vec3::new(0.5, 3.0, -7.0), 1e-5), "{back:?}");
    }
}
