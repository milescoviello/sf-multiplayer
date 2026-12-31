use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{direction, length, lerp};

use super::engine::{Color32, Plane, Ray, Vec2, Vec4};
use crate::text_examples::matrix::Matrix;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub tangents: Vec<Vec4>,
    pub colors32: Vec<Color32>,
    pub uv: Vec<Vec2>,
    pub uv2: Vec<Vec2>,
    pub triangles: Vec<Vec<i32>>,
}

impl Mesh {
    pub fn remove_empty_submeshes(&mut self, materials: &mut Vec<Option<usize>>, split_sub_mesh_index: &mut i32) {
        if self.triangles.len() < 2 {
            return;
        }
        let is_filled = |place: &usize| !self.triangles[*place].is_empty();
        let kept: Vec<usize> = (0..self.triangles.len()).filter(is_filled).collect();
        let left_out = (0..self.triangles.len()).filter(|place| !is_filled(place));
        *split_sub_mesh_index += left_out.filter(|place| (*place as i32) < *split_sub_mesh_index).count() as i32;
        if !kept.is_empty() {
            *materials = kept.iter().map(|place| materials[*place]).collect();
        }
        self.triangles.retain(|triangles| !triangles.is_empty());
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VertexData {
    pub vertex_hash: i32,
    pub vertex: Vec3,
    pub normal: Option<Vec3>,
    pub tangent: Option<Vec4>,
    pub color32: Option<Color32>,
    pub mapping1: Option<Vec2>,
    pub mapping2: Option<Vec2>,
}

fn lerp_vector(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    vec3(lerp(from.x, to.x, share), lerp(from.y, to.y, share), lerp(from.z, to.z, share))
}

fn lerp_mapping(from: Vec2, to: Vec2, share: f32) -> Vec2 {
    std::array::from_fn(|axis| lerp(from[axis], to[axis], share))
}

fn lerp_color(from: Color32, to: Color32, share: f32) -> Color32 {
    let share = f64::from(share.clamp(0.0, 1.0));
    let part = |from: u8, to: u8| (f64::from(from) + f64::from(i32::from(to) - i32::from(from)) * share) as i32 as u8;
    std::array::from_fn(|channel| part(from[channel], to[channel]))
}

fn both<T: Copy>(one: Option<T>, other: Option<T>, missing: T, mix: impl Fn(T, T) -> T) -> Option<T> {
    one.map(|one| mix(one, other.unwrap_or(missing)))
}

fn xyz([x, y, z, _]: Vec4) -> Vec3 {
    vec3(x, y, z)
}

impl VertexData {
    pub fn new(vertex_hash: i32) -> Self {
        Self {
            vertex_hash,
            vertex: Vec3::ZERO,
            normal: None,
            tangent: None,
            color32: None,
            mapping1: None,
            mapping2: None,
        }
    }

    pub fn lerp(vertex_hash: i32, one: &Self, other: &Self, share: f32) -> Self {
        const WHITE: Color32 = [u8::MAX; 4];
        Self {
            vertex_hash,
            vertex: lerp_vector(one.vertex, other.vertex, share),
            normal: both(one.normal, other.normal, Vec3::ZERO, |a, b| lerp_vector(a, b, share)),
            tangent: both(one.tangent, other.tangent, [0.0; 4], |a, b| {
                let Vec3 { x, y, z } = lerp_vector(xyz(a), xyz(b), share);
                [x, y, z, a[3]]
            }),
            color32: both(one.color32, other.color32, WHITE, |a, b| lerp_color(a, b, share)),
            mapping1: both(one.mapping1, other.mapping1, [0.0; 2], |a, b| lerp_mapping(a, b, share)),
            mapping2: both(one.mapping2, other.mapping2, [0.0; 2], |a, b| lerp_mapping(a, b, share)),
        }
    }

    pub fn clip_against_plane(vertex_hash: i32, ends: [&Self; 2], [a, b]: [Vec3; 2], plane: &Plane) -> Option<Self> {
        let enter = plane.raycast(&Ray::new(a, direction(b - a))).ok()?;
        Some(Self::lerp(vertex_hash, ends[0], ends[1], enter / length(b - a)))
    }

    pub fn build_vertex_data_array(mesh: &Mesh, to_world: Option<&Matrix>) -> Vec<Self> {
        let turned = |own: Vec3| to_world.map_or(own, |to_world| to_world.multiply_vector(own));
        let build = |(index, vertex): (usize, &Vec3)| Self {
            vertex_hash: -1,
            vertex: to_world.map_or(*vertex, |to_world| to_world.multiply_point_3x4(*vertex)),
            normal: mesh.normals.get(index).map(|normal| turned(*normal)),
            tangent: mesh.tangents.get(index).map(|tangent| {
                let Vec3 { x, y, z } = turned(xyz(*tangent));
                [x, y, z, tangent[3]]
            }),
            color32: mesh.colors32.get(index).copied(),
            mapping1: mesh.uv.get(index).copied(),
            mapping2: mesh.uv2.get(index).copied(),
        };
        mesh.vertices.iter().enumerate().map(build).collect()
    }

    pub fn set_mesh_data_from_vertex_data_array(all: &[Self], to_local: Option<&Matrix>) -> Mesh {
        let turned = |own: Vec3| to_local.map_or(own, |to_local| to_local.multiply_vector(own));
        let first = all.first().cloned().unwrap_or_else(|| Self::new(-1));
        let normals = all.iter().map(|own| turned(own.normal.unwrap_or_default()));
        let tangents = all.iter().map(|own| {
            let own = own.tangent.unwrap_or_default();
            let Vec3 { x, y, z } = turned(xyz(own));
            [x, y, z, own[3]]
        });
        let kept = |is_kept: bool| if is_kept { all } else { &[] };
        Mesh {
            vertices: all.iter().map(|own| to_local.map_or(own.vertex, |mtx| mtx.multiply_point(own.vertex))).collect(),
            normals: normals.take(kept(first.normal.is_some()).len()).collect(),
            tangents: tangents.take(kept(first.tangent.is_some()).len()).collect(),
            colors32: kept(first.color32.is_some()).iter().map(|own| own.color32.unwrap_or([u8::MAX; 4])).collect(),
            uv: kept(first.mapping1.is_some()).iter().map(|own| own.mapping1.unwrap_or_default()).collect(),
            uv2: kept(first.mapping2.is_some()).iter().map(|own| own.mapping2.unwrap_or_default()).collect(),
            triangles: vec![],
        }
    }
}
