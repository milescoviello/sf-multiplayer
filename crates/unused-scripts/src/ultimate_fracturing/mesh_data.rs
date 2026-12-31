use std::collections::HashMap;

use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::{cross, distance, length};

use super::fracturer::FlatTriangle;
use super::mesh_data_connectivity::{Face, MeshDataConnectivity};
use super::mesh_face_connectivity::MeshFaceConnectivity;
use super::parameters::{EPSILON_DISTANCE_PLANE, EPSILON_DISTANCE_VERTEX, VERTICES_SPACE_SUBDIVISION};
use super::vertex_data::{Mesh, VertexData};
use crate::text_examples::matrix::Matrix;

const CORNERS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

#[derive(Clone, Debug)]
pub struct MeshData {
    pub indices: Vec<Vec<i32>>,
    pub split_close_sub_mesh: Option<usize>,
    pub vertex_data: Vec<VertexData>,
    pub place: Place,
    pub min: Vec3,
    pub max: Vec3,
    pub current_vertex_hash: i32,
    pub materials: Vec<Option<usize>>,
    pub connectivity: MeshDataConnectivity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAxis {
    X,
    Y,
    Z,
    Longest,
}

fn size_along(own: &MeshData, axis: SplitAxis) -> f64 {
    let size = [0, 1, 2].map(|axis| f64::from(own.max.to_array()[axis]) - f64::from(own.min.to_array()[axis]));
    match axis {
        SplitAxis::X => size[0],
        SplitAxis::Y => size[1],
        SplitAxis::Z => size[2],
        SplitAxis::Longest => f64::from(size.map(|size| size as f32).into_iter().fold(f32::MIN, f32::max)),
    }
}

pub fn increasing_size(axis: SplitAxis, a: &MeshData, b: &MeshData) -> i32 {
    if size_along(a, axis) - size_along(b, axis) < 0.0 { -1 } else { 1 }
}

pub fn decreasing_size(axis: SplitAxis, a: &MeshData, b: &MeshData) -> i32 {
    if size_along(a, axis) - size_along(b, axis) < 0.0 { 1 } else { -1 }
}

pub struct Parts<'a> {
    pub materials: Option<&'a [Option<usize>]>,
    pub indices: Vec<Vec<i32>>,
    pub vertex_data: Vec<VertexData>,
    pub split_close_sub_mesh: Option<usize>,
    pub place: Place,
}

pub struct Sources<'a> {
    pub faces: &'a mut MeshFaceConnectivity,
    pub mesh: &'a MeshDataConnectivity,
    pub indices: &'a [Vec<i32>],
    pub vertex_data: &'a [VertexData],
}

struct Search {
    faces_remaining: Vec<Vec<usize>>,
    linear_face_index_start: Vec<usize>,
    indices: Vec<Vec<i32>>,
    vertex_data: Vec<VertexData>,
    vertex_remap: HashMap<i32, i32>,
    connectivity: MeshDataConnectivity,
}

impl MeshData {
    pub fn new(parts: Parts, transform_vertices: Option<&Matrix>, builds_vertex_hash_data: bool) -> Self {
        let Parts { materials, indices, mut vertex_data, split_close_sub_mesh, place } = parts;
        for own in &mut vertex_data {
            own.vertex = transform_vertices.map_or(own.vertex, |mtx| mtx.multiply_point_3x4(own.vertex));
        }
        let (min, max) = Self::compute_min_max(&vertex_data);
        let mut made = Self {
            indices,
            split_close_sub_mesh,
            vertex_data,
            place,
            min,
            max,
            current_vertex_hash: 0,
            materials: materials.map_or_else(|| vec![None], <[_]>::to_vec),
            connectivity: MeshDataConnectivity::default(),
        };
        if builds_vertex_hash_data {
            made.build_vertex_hash_data();
        }
        made
    }

    pub fn of_mesh(
        place: Place,
        mesh: &Mesh,
        materials: Option<&[Option<usize>]>,
        to_world: Option<&Matrix>,
        split_close_sub_mesh: Option<usize>,
        builds_vertex_hash_data: bool,
    ) -> Self {
        let vertex_data = VertexData::build_vertex_data_array(mesh, to_world);
        let parts = Parts { materials, indices: mesh.triangles.clone(), vertex_data, split_close_sub_mesh, place };
        Self::new(parts, None, builds_vertex_hash_data)
    }

    pub fn create_box_mesh_data(place: Place, min: Vec3, max: Vec3) -> Self {
        const TRIANGLES: [i32; 36] = [
            1, 0, 3, 1, 3, 2, 4, 5, 7, 5, 6, 7, 0, 4, 3, 4, 7, 3, 7, 2, 3, 7, 6, 2, 5, 0, 1, 5, 4, 0, 6, 1, 2, 6, 5, 1,
        ];
        let around =
            |y: f32| [vec3(min.x, y, min.z), vec3(min.x, y, max.z), vec3(max.x, y, max.z), vec3(max.x, y, min.z)];
        let corners = [around(min.y), around(max.y)].concat();
        let vertex = |(hash, vertex): (usize, &Vec3)| VertexData { vertex: *vertex, ..VertexData::new(hash as i32) };
        Self {
            indices: vec![TRIANGLES.to_vec()],
            split_close_sub_mesh: Some(0),
            vertex_data: corners.iter().enumerate().map(vertex).collect(),
            place,
            min,
            max,
            current_vertex_hash: corners.len() as i32,
            materials: vec![None],
            connectivity: MeshDataConnectivity::default(),
        }
    }

    #[must_use]
    pub fn get_deep_copy(&self) -> Self {
        self.clone()
    }

    pub fn fill_mesh_filter(&self, to_local: Option<&Matrix>) -> Mesh {
        let filled = VertexData::set_mesh_data_from_vertex_data_array(&self.vertex_data, to_local);
        Mesh { triangles: self.indices.clone(), ..filled }
    }

    pub fn compute_min_max(vertex_data: &[VertexData]) -> (Vec3, Vec3) {
        let (mut min, mut max) = (vec3(f32::MAX, f32::MAX, f32::MAX), vec3(f32::MIN, f32::MIN, f32::MIN));
        let lower = |own: f32, other: f32| if own < other { own } else { other };
        let higher = |own: f32, other: f32| if own > other { own } else { other };
        for VertexData { vertex, .. } in vertex_data {
            min = vec3(lower(vertex.x, min.x), lower(vertex.y, min.y), lower(vertex.z, min.z));
            max = vec3(higher(vertex.x, max.x), higher(vertex.y, max.y), higher(vertex.z, max.z));
        }
        (min, max)
    }

    fn build_vertex_hash_data(&mut self) {
        let spaces = self.vertex_data.len() / VERTICES_SPACE_SUBDIVISION + 1;
        let (low, high) = (f64::from(self.min.y), f64::from(self.max.y));
        let ends = |space: usize| (low + (space + 1) as f64 / spaces as f64 * (high - low)) as f32;
        let ends: Vec<f32> = (0..spaces).map(ends).collect();
        let mut known: Vec<Vec<(i32, Vec3)>> = vec![vec![]; spaces];
        self.current_vertex_hash = 0;
        for own in &mut self.vertex_data {
            let vertex = own.vertex;
            let place = ((f64::from(vertex.y) - low) / (high - low) * spaces as f64) as f32;
            let space = (place.floor() as i32).clamp(0, spaces as i32 - 1) as usize;
            let is_at =
                |end: usize| ((f64::from(ends[end]) - f64::from(vertex.y)) as f32).abs() < EPSILON_DISTANCE_PLANE;
            let above = (space < spaces - 1 && is_at(space)).then_some(space + 1);
            let below = (space > 0 && is_at(space - 1)).then(|| space - 1);
            let is_here = |(_, other): &&(i32, Vec3)| distance(*other, vertex) < EPSILON_DISTANCE_VERTEX;
            let searched = [Some(space), above, below].into_iter().flatten();
            let found =
                searched.filter_map(|space| known[space].iter().find(is_here)).next_back().map(|(hash, _)| *hash);
            own.vertex_hash = found.unwrap_or_else(|| {
                let hash = self.current_vertex_hash;
                self.current_vertex_hash += 1;
                known[space].push((hash, vertex));
                hash
            });
        }
    }

    pub fn faces(&self) -> impl Iterator<Item = Face> {
        let faces = |(sub_mesh, indices): (usize, &Vec<i32>)| {
            (0..indices.len() / CORNERS).map(move |face_index| Face { sub_mesh, face_index })
        };
        self.indices.iter().enumerate().flat_map(faces)
    }

    pub fn indices_of(&self, face: Face) -> [usize; CORNERS] {
        let first = face.face_index * CORNERS;
        [0, 1, 2].map(|corner| self.indices[face.sub_mesh][first + corner] as usize)
    }

    pub fn corners_of(&self, face: Face) -> [Vec3; CORNERS] {
        self.indices_of(face).map(|index| self.vertex_data[index].vertex)
    }

    pub fn get_shared_faces_area(&self, other: &Self, is_split_by_planes: bool) -> Option<f32> {
        let doubled_area = |[a, b, c]: [Vec3; CORNERS]| length(cross(c - a, b - a));
        let mut shared = None;
        for (hash, faces) in self.connectivity.hash_to_faces.iter() {
            let Some(others) = other.connectivity.hash_to_faces.get(hash) else { continue };
            for own_face in faces {
                let own_area = doubled_area(self.corners_of(*own_face));
                for other_face in others {
                    let other_area = doubled_area(other.corners_of(*other_face));
                    let touches = Self::face2_inside_face1(is_split_by_planes, (self, *own_face), (other, *other_face))
                        || Self::face2_inside_face1(is_split_by_planes, (other, *other_face), (self, *own_face));
                    if touches {
                        let before = f64::from(shared.unwrap_or(0.0_f32));
                        shared = Some((before + f64::from(own_area.min(other_area))) as f32);
                    }
                }
            }
        }
        shared
    }

    fn face2_inside_face1(
        is_split_by_planes: bool,
        (one, face1): (&Self, Face),
        (other, face2): (&Self, Face),
    ) -> bool {
        let is_whole = |own: &Self, face: Face| !own.connectivity.face_to_is_clipped.contains_key(&face);
        if is_split_by_planes && is_whole(one, face1) && is_whole(other, face2) {
            return true;
        }
        FlatTriangle::new(one.corners_of(face1)).is_some_and(|own| own.is_touched_by(other.corners_of(face2)))
    }

    pub fn post_process_connectivity(
        &self,
        sources: &mut Sources,
        split_close_sub_mesh: Option<usize>,
        current_vertex_hash: i32,
        transforms_to_local: bool,
    ) -> Vec<Self> {
        let faces = |indices: &Vec<i32>| (0..indices.len() / CORNERS).collect();
        let starts = sources.indices.iter().scan(0, |next, indices| {
            let start = *next;
            *next += indices.len() / CORNERS;
            Some(start)
        });
        let mut search = Search {
            faces_remaining: sources.indices.iter().map(faces).collect(),
            linear_face_index_start: starts.collect(),
            indices: vec![],
            vertex_data: vec![],
            vertex_remap: HashMap::new(),
            connectivity: MeshDataConnectivity::default(),
        };
        let mut found = Vec::new();
        while Self::still_has_faces_to_process(&search.faces_remaining) {
            for sub_mesh in 0..sources.indices.len() {
                let Some(face) = search.faces_remaining[sub_mesh].first().copied() else { continue };
                search.vertex_remap.clear();
                search.vertex_data.clear();
                search.connectivity = MeshDataConnectivity::default();
                search.indices = vec![vec![]; sources.indices.len()];
                search.look_for_closed_object(sources, sub_mesh, face);
                let (low, high) = Self::compute_min_max(&search.vertex_data);
                let position = (low + high) * 0.5;
                let place = Place { position, ..self.place };
                let to_local = Matrix::trs(position, place.rotation, place.scale);
                let parts = Parts {
                    materials: Some(&self.materials),
                    indices: search.indices.clone(),
                    vertex_data: search.vertex_data.clone(),
                    split_close_sub_mesh,
                    place,
                };
                let made = Self::new(parts, transforms_to_local.then_some(&to_local), false);
                let connectivity = search.connectivity.clone();
                found.push(Self { current_vertex_hash, connectivity, ..made });
            }
        }
        found
    }

    fn still_has_faces_to_process(faces_remaining: &[Vec<usize>]) -> bool {
        faces_remaining.iter().any(|faces| !faces.is_empty())
    }
}

impl Search {
    fn look_for_closed_object(&mut self, sources: &mut Sources, sub_mesh: usize, face: usize) {
        let mut open = vec![(sub_mesh, face, None)];
        while let Some((sub_mesh, face, visited)) = open.pop() {
            let own = self.linear_face_index_start[sub_mesh] + face;
            let neighbors: Vec<usize> = {
                let triangle = &sources.faces.triangles[own];
                let meshes = triangle.neighbor_sub_meshes.iter().flatten();
                let beside = meshes.zip(triangle.neighbor_triangles.iter().flatten());
                beside.map(|(sub_mesh, face)| self.linear_face_index_start[*sub_mesh] + face).collect()
            };
            let next = if let Some(next) = visited {
                next
            } else {
                if sources.faces.triangles[own].visited {
                    continue;
                }
                self.take_the_face(sources, sub_mesh, face);
                sources.faces.triangles[own].visited = true;
                0
            };
            let is_new = |place: &usize| !sources.faces.triangles[neighbors[*place]].visited;
            if let Some(place) = (next..neighbors.len()).find(is_new) {
                open.push((sub_mesh, face, Some(place + 1)));
                let neighbor = &sources.faces.triangles[neighbors[place]];
                open.push((neighbor.sub_mesh, neighbor.triangle, None));
            }
        }
    }

    fn take_the_face(&mut self, sources: &Sources, sub_mesh: usize, face: usize) {
        let source = Face { sub_mesh, face_index: face };
        let dest = Face { sub_mesh, face_index: self.indices[sub_mesh].len() / CORNERS };
        self.connectivity.notify_remapped_face(sources.mesh, source, dest);
        for index in &sources.indices[sub_mesh][face * CORNERS..][..CORNERS] {
            let next = self.vertex_data.len() as i32;
            let place = *self.vertex_remap.entry(*index).or_insert(next);
            if place == next {
                self.vertex_data.push(sources.vertex_data[*index as usize].clone());
            }
            self.indices[sub_mesh].push(place);
        }
        self.faces_remaining[sub_mesh].retain(|own| *own != face);
    }
}
