use sf_physics::math::Vec3;

use super::dictionary::Dictionary;
use super::edges::EdgeKey;

const CORNERS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideData {
    pub face: usize,
    pub sub_mesh: usize,
    pub sub_mesh_face: usize,
    pub edge_pos: usize,
    pub vertex_data_v1: usize,
    pub vertex_data_v2: usize,
}

#[derive(Clone, Debug)]
pub struct EdgeData {
    pub edge_index: usize,
    vertex1_hash: i32,
    vertex2_hash: i32,
    pub v1: Vec3,
    pub v2: Vec3,
    pub sides: Vec<SideData>,
}

impl EdgeData {
    pub fn new(edge_index: usize, [v1, v2]: [Vec3; 2], [vertex1_hash, vertex2_hash]: [i32; 2], side: SideData) -> Self {
        Self { edge_index, vertex1_hash, vertex2_hash, v1, v2, sides: vec![side] }
    }

    pub fn compare(&self, vertex1_hash: i32, vertex2_hash: i32) -> bool {
        EdgeKey { a: self.vertex1_hash, b: self.vertex2_hash }.compare_to(vertex1_hash, vertex2_hash)
    }

    pub fn add_side_data(&mut self, side: SideData) {
        self.sides.push(side);
    }

    pub fn has_more_than_one_side(&self) -> bool {
        self.sides.len() > 1
    }
}

#[derive(Clone, Debug)]
pub struct TriangleData {
    pub sub_mesh: usize,
    pub triangle: usize,
    pub edges: [Option<usize>; CORNERS],
    pub neighbor_sub_meshes: [Vec<usize>; CORNERS],
    pub neighbor_triangles: [Vec<usize>; CORNERS],
    pub visited: bool,
}

impl TriangleData {
    pub fn new(sub_mesh: usize, triangle: usize) -> Self {
        Self {
            sub_mesh,
            triangle,
            edges: [None; CORNERS],
            neighbor_sub_meshes: Default::default(),
            neighbor_triangles: Default::default(),
            visited: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshFaceConnectivity {
    pub triangles: Vec<TriangleData>,
    edges: Vec<EdgeData>,
    edge_indices: Vec<usize>,
    edge_of_key: Dictionary<EdgeKey, usize>,
    sub_mesh_triangle_count: Dictionary<usize, usize>,
}

impl MeshFaceConnectivity {
    pub fn edges(&self) -> &[EdgeData] {
        &self.edges
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn reset_visited(&mut self) {
        self.triangles.iter_mut().for_each(|triangle| triangle.visited = false);
    }

    pub fn add_edge(&mut self, sub_mesh: usize, ends: [Vec3; 2], hashes: [i32; 2], vertex_data: [usize; 2]) {
        let edge_count = self.edge_indices.len();
        let (edge_pos, face) = (edge_count % CORNERS, edge_count / CORNERS);
        let sub_mesh_face = *self.sub_mesh_triangle_count.get_or_add(sub_mesh, || 0);
        let [vertex_data_v1, vertex_data_v2] = vertex_data;
        let side = SideData { face, sub_mesh, sub_mesh_face, edge_pos, vertex_data_v1, vertex_data_v2 };
        let next = self.edges.len();
        let edge = *self.edge_of_key.get_or_add(EdgeKey { a: hashes[0], b: hashes[1] }, || next);
        if edge == next {
            self.edges.push(EdgeData::new(edge, ends, hashes, side));
        } else {
            self.edges[edge].add_side_data(side);
        }
        self.edge_indices.push(edge);
        if edge_pos == CORNERS - 1 {
            self.add_the_triangle(face, sub_mesh, sub_mesh_face);
        }
    }

    fn add_the_triangle(&mut self, face: usize, sub_mesh: usize, sub_mesh_face: usize) {
        let mut own = TriangleData::new(sub_mesh, sub_mesh_face);
        for corner in 0..CORNERS {
            let edge = self.edge_indices[face * CORNERS + corner];
            own.edges[corner] = Some(edge);
            for side in self.edges[edge].sides.iter().filter(|side| side.face != face) {
                let other = &mut self.triangles[side.face];
                other.neighbor_sub_meshes[side.edge_pos].push(sub_mesh);
                other.neighbor_triangles[side.edge_pos].push(sub_mesh_face);
                own.neighbor_sub_meshes[corner].push(side.sub_mesh);
                own.neighbor_triangles[corner].push(side.sub_mesh_face);
            }
        }
        self.triangles.push(own);
        *self.sub_mesh_triangle_count.get_or_add(sub_mesh, || 0) += 1;
    }
}
