use std::rc::Rc;
use std::sync::atomic::AtomicI32;

use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{distance, dot};
use sf_poly2tri::{
    P2T, Point2D, PointRef, PointSet, Polygon, PolygonPoint, PolygonUtil, Result, TriangleRef, Triangulatable,
};

use super::dictionary::Dictionary;
use super::edges::{CapEdge, EdgeKey, SharedVertex};
use super::fracture_settings::FractureSettings;
use super::mesh_data_connectivity::{Face, MeshDataConnectivity};
use super::mesh_face_connectivity::MeshFaceConnectivity;
use super::parameters::{EPSILON_CAP_PRECISION_MIN, EPSILON_DISTANCE_VERTEX};
use super::vertex_data::VertexData;
use crate::text_examples::matrix::Matrix;

const CORNERS: usize = 3;
const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
const WHITE: [u8; 4] = [u8::MAX; 4];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CapLoop {
    pub vertices: Vec<Vec3>,
    pub hashes: Vec<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct Side {
    pub vertex_data: Vec<VertexData>,
    pub indices: Vec<Vec<i32>>,
    pub faces: MeshFaceConnectivity,
    pub connectivity: MeshDataConnectivity,
}

pub struct Cap<'a> {
    pub settings: &'a FractureSettings,
    pub loops: &'a [CapLoop],
    pub is_vertex_soup: bool,
    pub connects_faces: bool,
    pub mesh_connectivity_hash: Option<i32>,
    pub split_close_sub_mesh: usize,
    pub plane: Matrix,
    pub to_local: [Matrix; 2],
}

struct Group {
    edges: Vec<CapEdge>,
    around: CapLoop,
}

impl Group {
    fn starting_with(edge: CapEdge) -> Self {
        let around = CapLoop { vertices: vec![edge.v1, edge.v2], hashes: vec![edge.hash1, edge.hash2] };
        Self { edges: vec![edge], around }
    }

    fn takes_one_of(&mut self, open: &mut Vec<CapEdge>) -> bool {
        let (first, last) = (self.edges[0], self.edges[self.edges.len() - 1]);
        for place in 0..open.len() {
            let edge = open[place];
            if last.shares_vertex1_of(&edge) == Some(SharedVertex::Second) {
                self.around.vertices.push(edge.v2);
                self.around.hashes.push(edge.hash2);
                self.edges.push(edge);
            } else if first.shares_vertex2_of(&edge) == Some(SharedVertex::First) {
                self.around.vertices.insert(0, edge.v1);
                self.around.hashes.insert(0, edge.hash1);
                self.edges.insert(0, edge);
            } else {
                continue;
            }
            open.remove(place);
            return true;
        }
        false
    }

    fn is_closed(&self) -> bool {
        let last = self.edges[self.edges.len() - 1];
        self.edges.len() >= CORNERS && last.shares_vertex1_of(&self.edges[0]) == Some(SharedVertex::Second)
    }

    fn into_loop(self) -> Option<CapLoop> {
        let CapLoop { mut vertices, mut hashes } = self.around;
        if distance(vertices[0], vertices[vertices.len() - 1]) < EPSILON_DISTANCE_VERTEX {
            vertices.pop();
            hashes.pop();
        }
        (vertices.len() >= CORNERS).then_some(CapLoop { vertices, hashes })
    }
}

pub fn add_cap_edge(edges: &mut Dictionary<EdgeKey, CapEdge>, hashes: [i32; 2], [v1, v2]: [Vec3; 2]) {
    let [hash1, hash2] = hashes;
    let edge = CapEdge { v1, v2, hash1, hash2, length: distance(v1, v2) };
    edges.get_or_add(EdgeKey { a: hash1, b: hash2 }, || edge);
}

pub fn resolve_cap(edges: &Dictionary<EdgeKey, CapEdge>) -> Option<Vec<CapLoop>> {
    if edges.len() < CORNERS {
        return None;
    }
    let mut open: Vec<CapEdge> = edges.iter().map(|(_, edge)| *edge).collect();
    let mut found = Vec::new();
    while !open.is_empty() {
        let mut group = Group::starting_with(open.remove(0));
        if open.is_empty() {
            break;
        }
        while group.takes_one_of(&mut open) && !group.is_closed() && !open.is_empty() {}
        found.extend(group.into_loop());
    }
    Some(found)
}

fn without_near_points(points: &[PointRef], precision: f64) -> Option<Vec<PointRef>> {
    let mut kept = points.to_vec();
    let mut before = points[points.len() - 1].clone();
    let mut place = 0;
    while place < kept.len() {
        let (x, y) = (kept[place].x() - before.x(), kept[place].y() - before.y());
        if (x * x + y * y).sqrt() < precision {
            kept.remove(place);
            if kept.len() < CORNERS {
                return None;
            }
        } else {
            before = kept[place].clone();
            place += 1;
        }
    }
    Some(kept)
}

fn outer_polygon(outlines: &[Vec<PointRef>], polygons: &[Polygon]) -> Option<usize> {
    let contains = |outer: usize, inner: usize| {
        let with_bounds = |place: usize| (outlines[place].as_slice(), polygons[place].bounds());
        PolygonUtil::polygon_contains_polygon_by(with_bounds(outer), with_bounds(inner), true)
    };
    let mut found = None;
    for one in 0..outlines.len() {
        let holds = |other: &usize| *other != one && (contains(one, *other) || contains(*other, one));
        if let Some(other) = (0..outlines.len()).find(holds) {
            found = Some(if contains(one, other) { one } else { other });
        }
    }
    found
}

fn with_holes(mut polygons: Vec<Polygon>, outer: usize) -> Polygon {
    let mut own = polygons.remove(outer);
    for hole in polygons {
        own.add_hole(hole);
    }
    own
}

fn triangles_of(surface: &mut dyn Triangulatable) -> Result<Option<Vec<TriangleRef>>> {
    P2T::triangulate(surface)?;
    Ok(surface.triangles()?.map(<[_]>::to_vec))
}

fn soup_of(points: &[PointRef]) -> Option<Vec<TriangleRef>> {
    PointSet::new(points).and_then(|mut own| triangles_of(&mut own)).ok().flatten()
}

pub fn create_indexed_mesh(triangles: &[TriangleRef], to_world: Option<&Matrix>) -> Result<(Vec<Vec3>, Vec<usize>)> {
    let (mut vertices, mut indices) = (Vec::<Vec3>::new(), Vec::new());
    for triangle in triangles {
        for corner in 0..CORNERS {
            let point = triangle.point_cw_from(&triangle.point(corner)?)?;
            let vertex = vec3(point.xf(), 0.0, point.yf());
            let is_same = |known: &Vec3| distance(vertex, *known) < EPSILON_DISTANCE_VERTEX;
            indices.push(vertices.iter().position(is_same).unwrap_or(vertices.len()));
            if indices.last() == Some(&vertices.len()) {
                vertices.push(vertex);
            }
        }
    }
    if let Some(to_world) = to_world {
        for vertex in &mut vertices {
            *vertex = to_world.multiply_point_3x4(*vertex);
        }
    }
    Ok((vertices, indices))
}

impl Cap<'_> {
    pub fn triangulate_constrained_delaunay(&self, sides: &mut [Side; 2], next_hash: &AtomicI32) -> Result<()> {
        let to_plane = self.plane.inverse();
        let on_plane = |cap: &CapLoop| -> Vec<[f64; 2]> {
            let flat = cap.vertices.iter().map(|vertex| to_plane.multiply_point_3x4(*vertex));
            flat.map(|vertex| [vertex.x, vertex.z].map(f64::from)).collect()
        };
        let flat: Vec<Vec<[f64; 2]>> = self.loops.iter().map(on_plane).collect();
        let made = |make: &dyn Fn(f64, f64) -> PointRef| -> Vec<Vec<PointRef>> {
            flat.iter().map(|points| points.iter().map(|[x, y]| make(*x, *y)).collect()).collect()
        };
        let outlines = made(&|x, y| Rc::new(Point2D::new(x, y)));
        let points = made(&PolygonPoint::at);
        let mut polygons = points.iter().map(|points| Polygon::new(points)).collect::<Result<Vec<_>>>()?;
        let precision = f64::from(EPSILON_CAP_PRECISION_MIN.max(self.settings.cap_precision_fix));
        let points: Vec<_> = points.iter().filter_map(|points| without_near_points(points, precision)).collect();
        if self.is_vertex_soup {
            let soup = points.first().and_then(|points| soup_of(points));
            return soup.map_or(Ok(()), |triangles| self.add_the_triangles(&triangles, sides, next_hash));
        }
        if let Some(outer) = outer_polygon(&outlines[..points.len()], &polygons) {
            polygons.truncate(points.len());
            if let Ok(triangles) = triangles_of(&mut with_holes(polygons, outer)) {
                return triangles.map_or(Ok(()), |triangles| self.add_the_triangles(&triangles, sides, next_hash));
            }
        }
        for points in &points {
            let triangles = Polygon::new(points).and_then(|mut own| triangles_of(&mut own)).ok().flatten();
            let triangles = triangles.or_else(|| soup_of(points));
            if let Some(triangles) = triangles {
                self.add_the_triangles(&triangles, sides, next_hash)?;
            }
        }
        Ok(())
    }

    fn add_the_triangles(&self, all: &[TriangleRef], sides: &mut [Side; 2], next_hash: &AtomicI32) -> Result<()> {
        let (vertices, indices) = create_indexed_mesh(all, Some(&self.plane))?;
        self.triangulate(&vertices, &indices, sides, next_hash);
        Ok(())
    }

    pub fn triangulate(&self, vertices: &[Vec3], indices: &[usize], sides: &mut [Side; 2], next_hash: &AtomicI32) {
        if sides.iter().any(|side| side.vertex_data.is_empty()) {
            return;
        }
        let hashes: Vec<i32> = vertices.iter().map(|vertex| self.compute_vertex_hash(*vertex)).collect();
        let starts = [0, 1].map(|side| sides[side].vertex_data.len());
        let up = self.plane.multiply_vector(UP);
        for ((side, to_local), outward) in sides.iter_mut().zip(&self.to_local).zip([-up, up]) {
            let made = self.vertices_of(vertices, &hashes, to_local, outward, &side.vertex_data[0]);
            side.vertex_data.extend(made);
        }
        for [a, b, c] in indices.as_chunks().0.iter().copied() {
            let triangle = [a, b, c];
            if triangle.iter().any(|corner| hashes[*corner] == -1) {
                continue;
            }
            let hash = self.mesh_connectivity_hash.unwrap_or_else(|| MeshDataConnectivity::get_new_hash(next_hash));
            for ((side, start), corners) in sides.iter_mut().zip(starts).zip([[a, b, c], [a, c, b]]) {
                self.add_the_face(side, start, corners, (vertices, &hashes), hash);
            }
        }
    }

    fn vertices_of(
        &self,
        vertices: &[Vec3],
        hashes: &[i32],
        to_local: &Matrix,
        outward: Vec3,
        like: &VertexData,
    ) -> Vec<VertexData> {
        let to_plane = self.plane.inverse();
        let normal = to_local.multiply_vector(outward * if self.settings.invert_cap_normals { -1.0 } else { 1.0 });
        let right = to_local.multiply_vector(self.plane.multiply_vector(RIGHT));
        let [tile_u, tile_v] = self.settings.split_mapping_tile;
        let make = |(vertex, hash): (&Vec3, &i32)| {
            let flat = to_plane.multiply_point_3x4(*vertex);
            let mapping = [flat.x * tile_u, flat.z * tile_v];
            VertexData {
                vertex_hash: *hash,
                vertex: *vertex,
                normal: Some(normal),
                tangent: Some([right.x, right.y, right.z, 0.0]),
                color32: like.color32.map(|_| WHITE),
                mapping1: like.mapping1.map(|_| mapping),
                mapping2: like.mapping2.map(|_| mapping),
            }
        };
        vertices.iter().zip(hashes).map(make).collect()
    }

    fn add_the_face(
        &self,
        side: &mut Side,
        start: usize,
        corners: [usize; CORNERS],
        (vertices, hashes): (&[Vec3], &[i32]),
        hash: i32,
    ) {
        let sub_mesh = self.split_close_sub_mesh;
        let indices = &mut side.indices[sub_mesh];
        if self.settings.generate_chunk_connection_info {
            side.connectivity.notify_new_cap_face(hash, Face { sub_mesh, face_index: indices.len() / CORNERS });
        }
        indices.extend(corners.map(|corner| (start + corner) as i32));
        if self.connects_faces {
            for place in 0..CORNERS {
                let ends = [corners[place], corners[(place + 1) % CORNERS]];
                let place_of = ends.map(|end| start + end);
                side.faces.add_edge(sub_mesh, ends.map(|end| vertices[end]), ends.map(|end| hashes[end]), place_of);
            }
        }
    }

    pub fn compute_vertex_hash(&self, vertex: Vec3) -> i32 {
        const TOO_FAR: f32 = EPSILON_CAP_PRECISION_MIN * EPSILON_CAP_PRECISION_MIN;
        let (mut nearest, mut found) = (f32::MAX, -1);
        for (known, hash) in self.loops.iter().flat_map(|own| own.vertices.iter().zip(&own.hashes)) {
            let away = dot(*known - vertex, *known - vertex);
            if away < nearest {
                (nearest, found) = (away, *hash);
            }
        }
        if nearest > TOO_FAR { -1 } else { found }
    }
}
