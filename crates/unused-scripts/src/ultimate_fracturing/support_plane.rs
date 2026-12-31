use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::{cross, direction, length};
use sf_physics::unity::{Object, look_with_up};

use super::engine::{Plane, Ray};
use super::vertex_data::Mesh;
use crate::text_examples::matrix::Matrix;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const SEGMENTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub center: Vec3,
    pub extents: Vec3,
}

impl Bounds {
    fn min(&self) -> Vec3 {
        self.center - self.extents
    }

    fn max(&self) -> Vec3 {
        self.center + self.extents
    }
}

#[derive(Clone, Debug)]
pub struct SupportPlane {
    pub gui_expanded: bool,
    pub gui_name: String,
    pub gui_show_in_scene: bool,
    pub plane_position: Vec3,
    pub plane_rotation: Quat,
    pub plane_scale: Vec3,
    pub plane_mesh: Mesh,
}

type Segment = [Vec3; 2];

struct Limits {
    right: f32,
    up: f32,
    forward: f32,
}

impl SupportPlane {
    pub fn new(fractured_object: &Object, source: Option<Bounds>) -> Self {
        const WIDER_BY: f64 = 1.3_f32 as f64;
        const ABOVE_THE_GROUND: f64 = 0.05_f32 as f64;
        let corners = [vec3(-1.0, 0.0, -1.0), vec3(-1.0, 0.0, 1.0), vec3(1.0, 0.0, 1.0), vec3(1.0, 0.0, -1.0)];
        let place = fractured_object.place().position;
        let wide = source.map_or(1.0, |Bounds { extents, .. }| {
            let [x, z] = [extents.x, extents.z].map(|part| (f64::from(part) * WIDER_BY) as f32);
            if z > x { z } else { x }
        });
        let plane_position = match source {
            Some(Bounds { extents, .. }) => {
                let below = (f64::from(extents.y) - ABOVE_THE_GROUND) as f32;
                fractured_object.inverse_point(place - vec3(0.0, below, 0.0))
            }
            None => vec3(0.0, (-0.5 + ABOVE_THE_GROUND) as f32, 0.0),
        };
        let inside = |corner: Vec3| fractured_object.inverse_point(corner * wide + place);
        Self {
            gui_expanded: true,
            gui_name: "New Support Plane".into(),
            gui_show_in_scene: true,
            plane_position,
            plane_rotation: Quat::IDENTITY,
            plane_scale: ONE,
            plane_mesh: Mesh {
                vertices: corners.map(inside).into(),
                normals: vec![UP; corners.len()],
                uv: vec![[0.0; 2]; corners.len()],
                triangles: vec![vec![0, 1, 2, 0, 2, 3]],
                ..Mesh::default()
            },
        }
    }

    pub fn get_local_matrix(&self) -> Matrix {
        Matrix::trs(self.plane_position, self.plane_rotation, self.plane_scale)
    }

    pub fn get_bounding_box_segments(bounds: &Bounds) -> [Segment; SEGMENTS] {
        let (min, max) = (bounds.min(), bounds.max());
        let around =
            |y: f32| [vec3(min.x, y, min.z), vec3(min.x, y, max.z), vec3(max.x, y, max.z), vec3(max.x, y, min.z)];
        let (below, above) = (around(min.y), around(max.y));
        std::array::from_fn(|segment| match segment {
            0..4 => [below[segment], below[(segment + 1) % 4]],
            4..8 => [above[segment - 4], above[(segment + 1) % 4]],
            _ => [below[segment - 8], above[segment - 8]],
        })
    }

    pub fn intersects_with(
        &self,
        fractured_object_to_world: &Matrix,
        other: &Object,
        bounds: &Bounds,
        below_is_also_valid: bool,
    ) -> bool {
        let to_world = fractured_object_to_world.multiply(&self.get_local_matrix());
        let corner = |index: usize| other.inverse_point(to_world.multiply_point_3x4(self.plane_mesh.vertices[index]));
        let [a, b, c] = [0, 1, 2].map(corner);
        let plane = Plane::through(a, b, c);
        let (forward, right) = (direction(b - a), direction(c - b));
        let to_plane = Matrix::trs(a, look_with_up(forward, cross(forward, right)), ONE).inverse();
        let limits = Limits {
            right: length(c - b),
            up: (f64::from(bounds.max().y) - f64::from(bounds.min().y)) as f32,
            forward: length(b - a),
        };
        let segments = Self::get_bounding_box_segments(bounds);
        let is_met = |segments: &[Segment]| {
            segments.iter().any(|segment| Self::test_segment_vs_plane(*segment, &plane, &to_plane, &limits))
        };
        if is_met(&segments) {
            return true;
        }
        let above = plane.get_distance_to_point(bounds.center);
        let lifted = segments.map(|segment| segment.map(|end| end + plane.normal * -above));
        below_is_also_valid && above < 0.0 && is_met(&lifted)
    }

    fn test_segment_vs_plane([v1, v2]: Segment, plane: &Plane, to_plane: &Matrix, limits: &Limits) -> bool {
        let ends = [v1, v2].map(|end| {
            let parts = end.to_array().into_iter().zip(plane.normal.to_array());
            let along: f64 = parts.map(|(end, normal)| f64::from(end) * f64::from(normal)).sum();
            f64::from((along + f64::from(plane.distance)) as f32)
        });
        if ends[0] * ends[1] > 0.0 {
            return false;
        }
        let toward = direction(v2 - v1);
        let Ok(enter) = plane.raycast(&Ray::new(v1, toward)) else { return false };
        let met = to_plane.multiply_point_3x4(v1 + toward * enter);
        enter <= limits.up && (0.0..=limits.right).contains(&met.x) && (0.0..=limits.forward).contains(&met.z)
    }
}
