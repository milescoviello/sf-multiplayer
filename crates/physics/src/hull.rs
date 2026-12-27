use crate::math::{Vec3, vec3};
use crate::sse;

#[derive(Clone, Debug)]
pub struct Face {
    pub normal: Vec3,
    pub offset: f32,
    pub corners: Vec<usize>,
    pub lowest: usize,
}

#[derive(Clone, Debug)]
pub struct Hull {
    pub corners: Vec<Vec3>,
    pub faces: Vec<Face>,
}

impl Hull {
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
        Self { corners, faces }
    }

    pub fn face_against(&self, normal: Vec3) -> usize {
        let mut found = 0;
        for (index, face) in self.faces.iter().enumerate().skip(1) {
            if sse::dot(normal, self.faces[found].normal) > sse::dot(normal, face.normal) {
                found = index;
            }
        }
        found
    }

    pub fn face_at(&self, point: Vec3, against: Vec3, tolerance: f32) -> usize {
        let above: Vec<f32> = self.faces.iter().map(|face| sse::dot(point, face.normal) + face.offset).collect();
        let off: Vec<f32> =
            above.iter().map(|above| if *above >= -tolerance { above.abs() } else { f32::INFINITY }).collect();
        let first_best = |better: &dyn Fn(usize, usize) -> bool| {
            (1..self.faces.len()).fold(0, |found, index| if better(index, found) { index } else { found })
        };
        let nearest = first_best(&|index, found| off[found] > off[index]);
        let least = off[nearest];
        if least.is_infinite() {
            return first_best(&|index, found| above[index] > above[found]);
        }
        let facing = |index: usize| sse::dot(sse::normalized(self.faces[index].normal), against);
        let mut found = nearest;
        for index in (0..self.faces.len()).filter(|index| *index != nearest && tolerance > off[*index] - least) {
            if facing(found) > facing(index) {
                found = index;
            }
        }
        found
    }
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
