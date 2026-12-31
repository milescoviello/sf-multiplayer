use std::collections::HashMap;

use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::cross;
use sf_physics::unity::look_with_up;

use super::cap::{Cap, Side, add_cap_edge, resolve_cap};
use super::dictionary::Dictionary;
use super::edges::{CapEdge, ClippedEdge, EdgeKey};
use super::engine::Plane;
use super::fracture_settings::FractureSettings;
use super::fracturer::{Fracturer, Progress};
use super::mesh_data::{MeshData, Parts, Place, Sources};
use super::mesh_data_connectivity::Face;
use super::parameters::EPSILON_DISTANCE_PLANE;
use super::vertex_data::VertexData;
use crate::text_examples::matrix::Matrix;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const CORNERS: usize = 3;
const CUT_A: usize = 3;
const CUT_B: usize = 4;

#[derive(Clone, Copy, Debug, Default)]
pub struct SplitOptions {
    pub force_no_progress_info: bool,
    pub force_no_island_generation: bool,
    pub force_no_chunk_connection_info: bool,
    pub force_no_island_connection_info: bool,
    pub force_no_cap: bool,
    pub force_cap_vertex_soup: bool,
    pub ignore_negative_side: bool,
    pub vertices_are_local: bool,
    pub mesh_connectivity_hash: Option<i32>,
}

struct Piece {
    stands_with: usize,
    adds: &'static [usize],
    triangles: &'static [[usize; CORNERS]],
    cap: [usize; 2],
}

struct Cut {
    edges: &'static [[usize; 2]],
    keeps_last_edge_first: bool,
    pieces: [Piece; 2],
}

const ONE_ON_THE_PLANE: [Cut; CORNERS] = [
    Cut {
        edges: &[[1, 2]],
        keeps_last_edge_first: false,
        pieces: [
            Piece { stands_with: 1, adds: &[0, 1, CUT_A], triangles: &[[0, 1, CUT_A]], cap: [CUT_A, 0] },
            Piece { stands_with: 2, adds: &[0, 2, CUT_A], triangles: &[[0, CUT_A, 2]], cap: [0, CUT_A] },
        ],
    },
    Cut {
        edges: &[[2, 0]],
        keeps_last_edge_first: false,
        pieces: [
            Piece { stands_with: 2, adds: &[1, 2, CUT_A], triangles: &[[1, 2, CUT_A]], cap: [CUT_A, 1] },
            Piece { stands_with: 0, adds: &[0, 1, CUT_A], triangles: &[[1, CUT_A, 0]], cap: [1, CUT_A] },
        ],
    },
    Cut {
        edges: &[[0, 1]],
        keeps_last_edge_first: false,
        pieces: [
            Piece { stands_with: 0, adds: &[0, 2, CUT_A], triangles: &[[0, CUT_A, 2]], cap: [CUT_A, 2] },
            Piece { stands_with: 1, adds: &[1, 2, CUT_A], triangles: &[[1, 2, CUT_A]], cap: [2, CUT_A] },
        ],
    },
];

const ONE_ALONE: [Cut; CORNERS] = [
    Cut {
        edges: &[[0, 1], [0, 2]],
        keeps_last_edge_first: false,
        pieces: [
            Piece { stands_with: 0, adds: &[0, CUT_A, CUT_B], triangles: &[[0, CUT_A, CUT_B]], cap: [CUT_A, CUT_B] },
            Piece {
                stands_with: 1,
                adds: &[1, 2, CUT_A, CUT_B],
                triangles: &[[CUT_A, 1, 2], [CUT_A, 2, CUT_B]],
                cap: [CUT_B, CUT_A],
            },
        ],
    },
    Cut {
        edges: &[[0, 1], [1, 2]],
        keeps_last_edge_first: false,
        pieces: [
            Piece {
                stands_with: 0,
                adds: &[0, 2, CUT_A, CUT_B],
                triangles: &[[0, CUT_A, CUT_B], [0, CUT_B, 2]],
                cap: [CUT_A, CUT_B],
            },
            Piece { stands_with: 1, adds: &[1, CUT_A, CUT_B], triangles: &[[CUT_A, 1, CUT_B]], cap: [CUT_B, CUT_A] },
        ],
    },
    Cut {
        edges: &[[0, 2], [1, 2]],
        keeps_last_edge_first: true,
        pieces: [
            Piece {
                stands_with: 0,
                adds: &[0, 1, CUT_A, CUT_B],
                triangles: &[[1, CUT_B, CUT_A], [1, CUT_A, 0]],
                cap: [CUT_B, CUT_A],
            },
            Piece { stands_with: 2, adds: &[2, CUT_A, CUT_B], triangles: &[[CUT_B, 2, CUT_A]], cap: [CUT_A, CUT_B] },
        ],
    },
];

enum Lies {
    InThePlane,
    Whole,
    CutAlong(&'static Cut),
}

fn how_it_lies(away: [f32; CORNERS]) -> Lies {
    let across = |a: usize, b: usize| f64::from(away[a]) * f64::from(away[b]);
    let is_near = away.map(|away| away.abs() < EPSILON_DISTANCE_PLANE);
    let on_plane = (0..CORNERS).filter(|corner| is_near[*corner]).collect::<Vec<_>>();
    match on_plane[..] {
        [_, _, _] => return Lies::InThePlane,
        [_, _] => return Lies::Whole,
        [near] if across((near + 1) % CORNERS, (near + 2) % CORNERS) > 0.0 => return Lies::Whole,
        _ if across(0, 1) > 0.0 && across(1, 2) > 0.0 => return Lies::Whole,
        [near] => return Lies::CutAlong(&ONE_ON_THE_PLANE[near]),
        _ => {}
    }
    match (across(0, 1) < 0.0, across(1, 2) < 0.0) {
        (true, false) => Lies::CutAlong(&ONE_ALONE[0]),
        (true, true) => Lies::CutAlong(&ONE_ALONE[1]),
        (false, true) => Lies::CutAlong(&ONE_ALONE[2]),
        (false, false) => Lies::InThePlane,
    }
}

#[derive(Clone, Copy)]
struct Corner {
    hash: i32,
    vertex: Vec3,
}

#[derive(Clone, Copy)]
struct Kept {
    islands: bool,
    chunk_connections: bool,
    caps: bool,
}

#[derive(Default)]
struct Half {
    side: Side,
    new_index: HashMap<i32, i32>,
    clipped: Dictionary<EdgeKey, ClippedEdge>,
}

impl Half {
    fn add_the_vertex(&mut self, own: VertexData) -> i32 {
        self.side.vertex_data.push(own);
        self.side.vertex_data.len() as i32 - 1
    }

    fn add_the_corner(&mut self, mesh: &MeshData, old: i32) -> i32 {
        let index = self.add_the_vertex(mesh.vertex_data[old as usize].clone());
        self.new_index.insert(old, index);
        index
    }

    fn known_index(&self, old: i32) -> i32 {
        self.new_index.get(&old).copied().unwrap_or(-1)
    }

    fn vertex_at(&self, index: i32) -> Vec3 {
        self.side.vertex_data[index as usize].vertex
    }

    fn add_the_piece(
        &mut self,
        mesh: &MeshData,
        olds: [i32; CORNERS],
        cut: &Cut,
        piece: &Piece,
        made: &[VertexData],
    ) -> [i32; 5] {
        let mut indices = [-1; 5];
        for (edge, ends) in cut.edges.iter().enumerate() {
            let old_ends = ends.map(|end| olds[end]);
            let Some(known) = self.clipped.get(&EdgeKey { a: old_ends[0], b: old_ends[1] }) else { continue };
            indices[CUT_A + edge] = known.clipped_index;
            if piece.adds.contains(&ends[0]) {
                indices[ends[0]] = known.get_first_index(old_ends[0]);
            } else {
                indices[ends[1]] = known.get_second_index(old_ends[1]);
            }
        }
        for corner in piece.adds.iter().filter(|corner| **corner < CORNERS) {
            if indices[*corner] == -1 {
                indices[*corner] = self.known_index(olds[*corner]);
            }
        }
        for corner in piece.adds {
            if indices[*corner] == -1 {
                indices[*corner] = match corner.checked_sub(CUT_A) {
                    Some(edge) => self.add_the_vertex(made[edge].clone()),
                    None => self.add_the_corner(mesh, olds[*corner]),
                };
            }
        }
        indices
    }

    fn remember_the_cuts(&mut self, olds: [i32; CORNERS], cut: &Cut, indices: [i32; 5]) {
        let mut edges: Vec<_> = cut.edges.iter().enumerate().collect();
        if cut.keeps_last_edge_first {
            edges.reverse();
        }
        for (edge, [a, b]) in edges {
            let clipped = ClippedEdge {
                old_index_a: olds[*a],
                old_index_b: olds[*b],
                new_index_a: indices[*a],
                new_index_b: indices[*b],
                clipped_index: indices[CUT_A + edge],
            };
            self.clipped.get_or_add(EdgeKey { a: olds[*a], b: olds[*b] }, || clipped);
        }
    }

    fn add_the_triangle(&mut self, kept: Kept, mesh: &MeshData, source: Face, corners: [(Corner, i32); CORNERS]) {
        let sub_mesh = source.sub_mesh;
        let indices = &mut self.side.indices[sub_mesh];
        if kept.chunk_connections {
            let dest = Face { sub_mesh, face_index: indices.len() / CORNERS };
            self.side.connectivity.notify_new_clipped_face(&mesh.connectivity, source, dest);
        }
        indices.extend(corners.map(|(_, index)| index));
        if kept.islands {
            for place in 0..CORNERS {
                let ends = [corners[place], corners[(place + 1) % CORNERS]];
                let vertices = ends.map(|(corner, _)| corner.vertex);
                let hashes = ends.map(|(corner, _)| corner.hash);
                self.side.faces.add_edge(sub_mesh, vertices, hashes, ends.map(|(_, index)| index as usize));
            }
        }
    }
}

struct Splitter<'a> {
    mesh: &'a MeshData,
    plane: Plane,
    kept: Kept,
    halves: [Half; 2],
    next_vertex_hash: i32,
    hash_of_cut: Dictionary<EdgeKey, i32>,
    cap_edges: Dictionary<EdgeKey, CapEdge>,
}

impl<'a> Splitter<'a> {
    fn new(mesh: &'a MeshData, plane: Plane, settings: &FractureSettings, options: &SplitOptions) -> Self {
        let sub_meshes = mesh.indices.len() + usize::from(mesh.split_close_sub_mesh.is_none());
        let half = || Half { side: Side { indices: vec![vec![]; sub_meshes], ..Side::default() }, ..Half::default() };
        Self {
            mesh,
            plane,
            kept: Kept {
                islands: settings.generate_islands && !options.force_no_island_generation,
                chunk_connections: settings.generate_chunk_connection_info && !options.force_no_chunk_connection_info,
                caps: !options.force_no_cap,
            },
            halves: [half(), half()],
            next_vertex_hash: mesh.current_vertex_hash,
            hash_of_cut: Dictionary::default(),
            cap_edges: Dictionary::default(),
        }
    }

    fn away_from_the_plane(&self, vertex: Vec3) -> f32 {
        let along = [(vertex.x, self.plane.normal.x), (vertex.y, self.plane.normal.y), (vertex.z, self.plane.normal.z)]
            .map(|(own, normal)| f64::from(own) * f64::from(normal));
        (along[0] + along[1] + along[2] + f64::from(self.plane.distance)) as f32
    }

    fn split_the_triangle(&mut self, source: Face) -> Option<()> {
        let first = source.face_index * CORNERS;
        let olds = [0, 1, 2].map(|corner| self.mesh.indices[source.sub_mesh][first + corner]);
        let corners = olds.map(|old| {
            let own = &self.mesh.vertex_data[old as usize];
            Corner { hash: own.vertex_hash, vertex: own.vertex }
        });
        let away = corners.map(|corner| self.away_from_the_plane(corner.vertex));
        match how_it_lies(away) {
            Lies::InThePlane => {}
            Lies::Whole => self.keep_the_triangle(source, olds, corners, away),
            Lies::CutAlong(cut) => self.cut_the_triangle(source, olds, corners, away, cut)?,
        }
        Some(())
    }

    fn keep_the_triangle(
        &mut self,
        source: Face,
        olds: [i32; CORNERS],
        corners: [Corner; CORNERS],
        away: [f32; CORNERS],
    ) {
        let farthest = away.into_iter().fold(0.0_f32, |far, own| if own.abs() > far.abs() { own } else { far });
        let half = &mut self.halves[usize::from(farthest < 0.0)];
        let indices = olds.map(|old| match half.known_index(old) {
            -1 => half.add_the_corner(self.mesh, old),
            known => known,
        });
        half.add_the_triangle(self.kept, self.mesh, source, [0, 1, 2].map(|corner| (corners[corner], indices[corner])));
        let is_near = away.map(|away| away.abs() < EPSILON_DISTANCE_PLANE);
        if !self.kept.caps || is_near.into_iter().filter(|is_near| *is_near).count() != 2 {
            return;
        }
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            if is_near[a] && is_near[b] {
                let ends = if farthest > 0.0 { [a, b] } else { [b, a] }.map(|end| corners[end]);
                add_cap_edge(&mut self.cap_edges, ends.map(|end| end.hash), ends.map(|end| end.vertex));
            }
        }
    }

    fn cut_the_triangle(
        &mut self,
        source: Face,
        olds: [i32; CORNERS],
        corners: [Corner; CORNERS],
        away: [f32; CORNERS],
        cut: &Cut,
    ) -> Option<()> {
        let half_of = |piece: &Piece| usize::from(away[piece.stands_with] < 0.0);
        let made = self.vertices_of_the_cut(olds, half_of(&cut.pieces[0]), cut)?;
        let mut corners = corners.to_vec();
        for piece in &cut.pieces {
            let half = &mut self.halves[half_of(piece)];
            let indices = half.add_the_piece(self.mesh, olds, cut, piece, &made);
            if corners.len() == CORNERS {
                let vertex_of = |(edge, own): (usize, &VertexData)| Corner {
                    hash: own.vertex_hash,
                    vertex: half.vertex_at(indices[CUT_A + edge]),
                };
                corners.extend(made.iter().enumerate().map(vertex_of));
            }
            for triangle in piece.triangles {
                let triangle = triangle.map(|corner| (corners[corner], indices[corner]));
                half.add_the_triangle(self.kept, self.mesh, source, triangle);
            }
            if self.kept.caps && half_of(piece) == 0 {
                let vertices = piece.cap.map(|end| half.vertex_at(indices[end]));
                add_cap_edge(&mut self.cap_edges, piece.cap.map(|end| corners[end].hash), vertices);
            }
            half.remember_the_cuts(olds, cut, indices);
        }
        Some(())
    }

    fn vertices_of_the_cut(&mut self, olds: [i32; CORNERS], first: usize, cut: &Cut) -> Option<Vec<VertexData>> {
        let mut made = Vec::new();
        for ends in cut.edges {
            let [a, b] = ends.map(|end| olds[end]);
            let [from, to] = [a, b].map(|old| &self.mesh.vertex_data[old as usize]);
            let next = self.next_vertex_hash;
            let hash = *self.hash_of_cut.get_or_add(EdgeKey { a: from.vertex_hash, b: to.vertex_hash }, || next);
            self.next_vertex_hash += i32::from(hash == next);
            made.push(if self.halves[first].clipped.contains_key(&EdgeKey { a, b }) {
                VertexData::new(hash)
            } else {
                VertexData::clip_against_plane(hash, [from, to], [from.vertex, to.vertex], &self.plane)?
            });
        }
        Some(made)
    }
}

impl Fracturer {
    pub fn split_mesh_using_plane(
        &self,
        mesh: &MeshData,
        settings: &FractureSettings,
        options: &SplitOptions,
        [normal, right, point]: [Vec3; 3],
        progress: Option<Progress>,
    ) -> Option<[Vec<MeshData>; 2]> {
        let split_close_sub_mesh = mesh.split_close_sub_mesh.unwrap_or(mesh.indices.len());
        let mut splitter = Splitter::new(mesh, Plane::at(normal, point), settings, options);
        for face in mesh.faces() {
            splitter.split_the_triangle(face)?;
        }
        let Splitter { kept, halves, next_vertex_hash, cap_edges, .. } = splitter;
        let mut sides = halves.map(|half| half.side);
        let places = [0, 1].map(|side| place_of(&sides[side], mesh));
        let to_local = places.map(|Place { position, rotation, scale }| {
            let (rotation, scale) = if options.vertices_are_local { (Quat::IDENTITY, ONE) } else { (rotation, scale) };
            Matrix::trs(position, rotation, scale).inverse()
        });
        let loops = if cap_edges.is_empty() { None } else { resolve_cap(&cap_edges) }.unwrap_or_default();
        let connects_faces = loops.len() > 1 && kept.islands;
        let cap = Cap {
            settings,
            loops: &loops,
            is_vertex_soup: options.force_cap_vertex_soup,
            connects_faces,
            mesh_connectivity_hash: options.mesh_connectivity_hash,
            split_close_sub_mesh,
            plane: Matrix::trs(point, look_with_up(cross(normal, right), normal), ONE),
            to_local,
        };
        cap.triangulate_constrained_delaunay(&mut sides, &self.current_shared_face_hash)
            .expect("every loop of a cap has three corners");
        let finished = |mut side: Side, place: Place| -> Vec<MeshData> {
            if connects_faces {
                let Side { faces, connectivity, indices, vertex_data } = &mut side;
                let mut sources = Sources { faces, mesh: connectivity, indices, vertex_data };
                let close = Some(split_close_sub_mesh);
                return mesh.post_process_connectivity(&mut sources, close, next_vertex_hash, false);
            }
            if side.vertex_data.is_empty() {
                return vec![];
            }
            vec![made_of(side, mesh, split_close_sub_mesh, place, next_vertex_hash)]
        };
        let [positive, negative] = sides;
        let positive = finished(positive, places[0]);
        let negative = if options.ignore_negative_side { vec![] } else { finished(negative, places[1]) };
        if connects_faces {
            return self.connect_the_islands([positive, negative], settings, options, progress);
        }
        Some([positive, negative])
    }

    fn connect_the_islands(
        &self,
        [mut all, negative]: [Vec<MeshData>; 2],
        settings: &FractureSettings,
        options: &SplitOptions,
        progress: Option<Progress>,
    ) -> Option<[Vec<MeshData>; 2]> {
        const MANY: usize = 10;
        let positive = all.len();
        all.extend(negative);
        if settings.generate_chunk_connection_info && !options.force_no_island_connection_info {
            let tells = progress
                .filter(|_| all.len() > MANY && !options.force_no_progress_info)
                .map(|progress| move |share: f32| progress("Fracturing", "Processing island connectivity...", share));
            let tells = tells.as_ref().map(|tells| tells as &dyn Fn(f32));
            self.connect_all(&mut all, options.vertices_are_local, settings, tells)?;
        }
        let negative = all.split_off(positive);
        Some([all, negative])
    }
}

fn place_of(side: &Side, mesh: &MeshData) -> Place {
    let position = if side.vertex_data.is_empty() {
        Vec3::ZERO
    } else {
        let (low, high) = MeshData::compute_min_max(&side.vertex_data);
        (low + high) * 0.5
    };
    Place { position, ..mesh.place }
}

fn made_of(side: Side, mesh: &MeshData, close_sub_mesh: usize, place: Place, current_vertex_hash: i32) -> MeshData {
    let parts = Parts {
        materials: Some(&mesh.materials),
        indices: side.indices,
        vertex_data: side.vertex_data,
        split_close_sub_mesh: Some(close_sub_mesh),
        place,
    };
    MeshData { connectivity: side.connectivity, current_vertex_hash, ..MeshData::new(parts, None, false) }
}
