use crate::cook::Convex;
use crate::gjk::{self, Support};
use crate::math::{Vec3, vec3};
use crate::sse;

const CORE_MARGIN_SHARE: f32 = 0.2;
const LEAST_MARGIN_SHARE: f32 = 0.05;
const MARGIN_SHARE: f32 = 0.25;
const MOST_MARGIN_PER_LENGTH: f32 = 0.15;

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub normal: Vec3,
    pub offset: f32,
    pub corners: Vec<usize>,
    pub lowest: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Stretch {
    points: Vec<Vec3>,
    scale: Vec3,
    inverse: Vec3,
}

/// The faces stay as they were made, without the scale: the engine keeps them so, and measures against them.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    pub corners: Vec<Vec3>,
    pub faces: Vec<Face>,
    pub faces_by_edge: Vec<[usize; 2]>,
    stretch: Option<Stretch>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub convex: Convex,
    pub hull: Hull,
    pub scale: Vec3,
    pub center: Vec3,
    pub inner_half: Vec3,
}

impl Solid {
    pub fn new(convex: Convex, scale: Vec3) -> Self {
        let hull = convex.hull.stretched(scale);
        let (center, inner_half) = (convex.center.multiply(scale), convex.inner_half.multiply(scale));
        Self { convex, hull, scale, center, inner_half }
    }

    pub fn margin(&self, length_scale: f32) -> f32 {
        (sse::smallest(self.inner_half) * MARGIN_SHARE).min(length_scale * MOST_MARGIN_PER_LENGTH)
    }

    pub fn core(&self) -> Core<'_> {
        let least = sse::smallest(self.inner_half);
        Core { hull: &self.hull, margin: least * CORE_MARGIN_SHARE, least_margin: least * LEAST_MARGIN_SHARE }
    }

    pub fn whole(&self) -> Core<'_> {
        Core { margin: 0.0, ..self.core() }
    }
}

impl Hull {
    pub fn new(corners: Vec<Vec3>, faces: Vec<Face>, faces_by_edge: Vec<[usize; 2]>) -> Self {
        Self { corners, faces, faces_by_edge, stretch: None }
    }

    pub fn of_box(half: Vec3) -> Self {
        let signs =
            [[-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1], [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]];
        let side = |sign: i32, half: f32| if sign > 0 { half } else { -half };
        let corners = signs.map(|[x, y, z]| vec3(side(x, half.x), side(y, half.y), side(z, half.z))).to_vec();
        let faces = [
            (vec3(0.0, 0.0, -1.0), half.z, [0, 3, 2, 1], 4),
            (vec3(1.0, 0.0, 0.0), half.x, [1, 2, 6, 5], 0),
            (vec3(0.0, 0.0, 1.0), half.z, [5, 6, 7, 4], 0),
            (vec3(-1.0, 0.0, 0.0), half.x, [4, 7, 3, 0], 1),
            (vec3(0.0, 1.0, 0.0), half.y, [3, 7, 6, 2], 0),
            (vec3(0.0, -1.0, 0.0), half.y, [4, 0, 1, 5], 2),
        ];
        let faces = faces
            .map(|(normal, half, corners, lowest)| Face { normal, offset: -half, corners: corners.to_vec(), lowest })
            .to_vec();
        Self::new(corners, faces, vec![])
    }

    pub fn stretched(&self, scale: Vec3) -> Self {
        if scale == vec3(1.0, 1.0, 1.0) {
            return self.clone();
        }
        let stretch = Stretch { points: self.corners.clone(), scale, inverse: scale.map(|part| 1.0 / part) };
        let corners = self.corners.iter().map(|corner| corner.multiply(scale)).collect();
        Self { corners, stretch: Some(stretch), ..self.clone() }
    }

    pub fn is_box(&self) -> bool {
        self.faces_by_edge.is_empty()
    }

    fn points(&self) -> &[Vec3] {
        self.stretch.as_ref().map_or(&self.corners, |stretch| &stretch.points)
    }

    fn direction_to_points(&self, direction: Vec3) -> Vec3 {
        self.stretch.as_ref().map_or(direction, |stretch| direction.multiply(stretch.scale))
    }

    fn to_points(&self, point: Vec3) -> Vec3 {
        self.stretch.as_ref().map_or(point, |stretch| point.multiply(stretch.inverse))
    }

    pub fn slope(&self, face: usize) -> Vec3 {
        self.to_points(self.faces[face].normal)
    }

    pub fn normal(&self, face: usize) -> Vec3 {
        sse::normalized(self.slope(face))
    }

    pub fn outline(&self, face: usize) -> Vec<Vec3> {
        self.faces[face].corners.iter().map(|corner| self.corners[*corner]).collect()
    }

    pub fn edges_of(&self, face: usize) -> impl Iterator<Item = Vec3> {
        let corners = self.faces[face].corners.clone();
        let ends = (0..corners.len()).map(move |at| (corners[at], corners[(at + corners.len() - 1) % corners.len()]));
        ends.map(|(start, end)| self.to_points(self.points()[end] - self.points()[start]))
    }

    pub fn reach_along(&self, face: usize) -> (Vec3, f32, f32) {
        let slope = self.slope(face);
        let Face { normal, offset, lowest, .. } = self.faces[face];
        let scale = 1.0 / sse::length(slope);
        (slope * scale, sse::dot(normal, self.points()[lowest]) * scale, -offset * scale)
    }

    pub fn reach(&self, direction: Vec3) -> (f32, f32) {
        let direction = self.direction_to_points(direction);
        let along = self.points().iter().map(|point| sse::dot(*point, direction));
        along.fold((f32::MAX, -f32::MAX), |(low, high), next| (low.min(next), high.max(next)))
    }

    pub fn farthest(&self, direction: Vec3) -> usize {
        let direction = self.direction_to_points(direction);
        let along = self.points().iter().map(|point| sse::dot(*point, direction)).enumerate();
        along.reduce(|best, next| if next.1 > best.1 { next } else { best }).map_or(0, |(index, _)| index)
    }

    pub fn face_against(&self, normal: Vec3) -> usize {
        let normal = self.direction_to_points(normal);
        let along = |face: usize| sse::dot(normal, self.faces[face].normal);
        let mut found = 0;
        for index in 1..self.faces.len() {
            if along(found) > along(index) {
                found = index;
            }
        }
        let mut edge_found = None;
        let mut most = along(found) * along(found);
        for (index, faces) in self.faces_by_edge.iter().enumerate() {
            let [one, other] = faces.map(|face| self.faces[face].normal);
            let middle = one + other;
            let squared = sse::dot(middle, middle);
            let facing = sse::dot(middle, -normal);
            if facing >= 0.0 && facing * facing > most * squared {
                most = facing * facing / squared;
                edge_found = Some(index);
            }
        }
        edge_found.map_or(found, |edge| {
            let [one, other] = self.faces_by_edge[edge];
            let facing = |face: usize| sse::dot(self.faces[face].normal, -normal);
            if facing(one) > facing(other) { one } else { other }
        })
    }

    pub fn crossed_by(&self, from: Vec3, along: Vec3) -> Option<f32> {
        const LEVEL: f32 = 1e-7;
        let (from, along) = (self.to_points(from), self.to_points(along));
        let (mut enters, mut leaves) = (0.0, 1.0);
        for face in &self.faces {
            let steep = sse::dot(face.normal, along);
            let above = sse::dot(face.normal, from) + face.offset;
            if LEVEL > steep.abs() {
                if above > 0.0 {
                    return None;
                }
            } else {
                let share = -(above / steep);
                if 0.0 > steep {
                    if share > enters {
                        enters = share;
                    }
                } else if leaves > share {
                    leaves = share;
                }
            }
            if enters > leaves {
                return None;
            }
        }
        Some(enters)
    }
}

pub struct Core<'a> {
    hull: &'a Hull,
    margin: f32,
    least_margin: f32,
}

impl gjk::Convex for Core<'_> {
    fn support(&self, direction: Vec3) -> Support {
        let id = self.hull.farthest(direction);
        Support { point: self.corner(id), id }
    }

    fn corner(&self, id: usize) -> Vec3 {
        let corner = self.hull.corners[id];
        if self.margin == 0.0 {
            return corner;
        }
        let faces = self.hull.faces.iter().enumerate().filter(|(_, face)| face.corners.contains(&id));
        let mut planes = faces.map(|(face, _)| {
            let normal = self.hull.normal(face);
            (normal, self.margin - sse::dot(corner, normal))
        });
        let mut next = || planes.next().unwrap_or((Vec3::ZERO, 0.0));
        meeting_point([next(), next(), next()])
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

    /// Only a scaled hull takes its margin off here: a slip of the engine that decides when a contact begins.
    fn cut_off(&self, id: usize) -> f32 {
        let cut = sse::length(self.hull.corners[id] - self.corner(id));
        if self.hull.stretch.is_some() { cut - self.margin } else { cut }
    }
}

fn meeting_point([(n1, d1), (n2, d2), (n3, d3)]: [(Vec3, f32); 3]) -> Vec3 {
    let across = n2.cross(n3);
    let depth = sse::dot(n1, across);
    let between = n3 * d2 - n2 * d3;
    let sum = n1.cross(between) - across * d1;
    sum.map(|part| part / depth)
}

pub fn flattened(normal: Vec3) -> [Vec3; 3] {
    let e = normal.z;
    if 0.9999 > e.abs() {
        let (vx, vy) = (-normal.y, normal.x);
        let h = 1.0 / (1.0 + e);
        let hvx = h * vx;
        let hvxy = hvx * vy;
        return [vec3(hvx * vx + e, hvxy, vy), vec3(hvxy, h * (vy * vy) + e, -vx), vec3(-vy, vx, e)];
    }
    let (from, up) = (vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.0));
    let (u, v) = (up - from, up - normal);
    let (c1, c2) = (-(2.0 / sse::dot(u, u)), -(2.0 / sse::dot(v, v)));
    let c3 = c1 * (c2 * sse::dot(u, v));
    let (c1u, c2v, c3v) = (u * c1, v * c2, v * c3);
    let column = |of: fn(Vec3) -> f32| u * of(c1u) + (v * of(c2v) + u * of(c3v));
    let [x, y, z] = [column(|w| w.x), column(|w| w.y), column(|w| w.z)];
    [vec3(x.x + 1.0, x.y, x.z), vec3(y.x, y.y + 1.0, y.z), vec3(z.x, z.y, z.z + 1.0)]
}
