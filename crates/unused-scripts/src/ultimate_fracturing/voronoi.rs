use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{self, AtomicUsize};
use std::thread::ScopedJoinHandle;

use sf_maps::UnityRandom;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{cross, direction, dot, product};
use sf_physics::unity::look_with_up;

use super::engine::Plane;
use super::fracture_settings::FractureSettings;
use super::fracturer::{Fracturer, Progress};
use super::mesh_data::MeshData;
use super::space_tree::SpaceTree;
use super::split::SplitOptions;
use crate::text_examples::matrix::Matrix;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoronoiCellKey {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl VoronoiCellKey {
    pub fn get_hash_code(&self) -> i32 {
        self.x.wrapping_add(self.y).wrapping_add(self.z)
    }
}

impl std::hash::Hash for VoronoiCellKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.get_hash_code().hash(state);
    }
}

#[derive(Clone, Debug)]
pub struct CellFace {
    pub plane: Matrix,
    pub adjacent_cell: usize,
}

impl CellFace {
    fn cut(&self) -> [Vec3; 3] {
        let [up, right] = [UP, RIGHT].map(|way| self.plane.multiply_vector(way));
        [up, right, self.plane.multiply_point_3x4(Vec3::ZERO)]
    }
}

#[derive(Clone, Debug)]
pub struct VoronoiCell {
    pub key: VoronoiCellKey,
    pub center: Vec3,
    pub min: Vec3,
    pub max: Vec3,
    pub faces: Vec<CellFace>,
}

#[derive(Clone, Copy, Debug)]
pub struct VoronoiPointDistance {
    pub index: usize,
    pub distance_squared: f32,
}

pub fn increasing_distance(a: &VoronoiPointDistance, b: &VoronoiPointDistance) -> Ordering {
    if a.distance_squared < b.distance_squared { Ordering::Less } else { Ordering::Greater }
}

pub fn create_mesh_connectivity_voronoi_hash(cell1: usize, cell2: usize) -> i32 {
    const APART: i32 = 256;
    let (high, low) = (cell1.max(cell2) as i32 + APART, cell1.min(cell2) as i32 + APART);
    (high << 16) | low
}

fn neighbor_reach(settings: &FractureSettings) -> i32 {
    if settings.voronoi_proximity_optimization { 2 } else { 20 }
}

pub fn create_cells(mesh: &MeshData, settings: &FractureSettings, random: &mut UnityRandom) -> Vec<VoronoiCell> {
    let counts = settings.voronoi_cells_count.map(|count| count.max(1));
    let (low, high) = (mesh.min.to_array(), mesh.max.to_array());
    let sizes: [f32; 3] =
        std::array::from_fn(|axis| ((f64::from(high[axis]) - f64::from(low[axis])) / f64::from(counts[axis])) as f32);
    let reach = neighbor_reach(settings) as f32;
    let reach = (f64::from(reach) + f64::from(reach) * 0.5 + f64::from(0.01_f32)) as f32;
    let away = Vec3::from_array(sizes.map(|size| size * reach));
    let mut cells = Vec::new();
    for x in 0..counts[0] {
        for y in 0..counts[1] {
            for z in 0..counts[2] {
                let at = [x, y, z];
                let middle = |axis: usize| {
                    let size = f64::from(sizes[axis]);
                    (f64::from(low[axis]) + size * 0.5 + size * f64::from(at[axis])) as f32
                };
                let mut moved = |axis: usize| {
                    let variation = settings.voronoi_cells_size_variation[axis];
                    let by = product([random.between(-1.0, 1.0), sizes[axis], 0.5, 0.99, variation]);
                    (f64::from(middle(axis)) + by) as f32
                };
                let center = Vec3::from_array(std::array::from_fn(&mut moved));
                let key = VoronoiCellKey { x, y, z };
                cells.push(VoronoiCell { key, center, min: center - away, max: center + away, faces: vec![] });
            }
        }
    }
    cells
}

fn face_between(center: Vec3, other: Vec3, adjacent_cell: usize) -> CellFace {
    let normal = direction(center - other);
    let plane = Plane::at(normal, (center + other) * 0.5);
    let (x, y, z) = (normal.x.abs(), normal.y.abs(), normal.z.abs());
    let mut forward = FORWARD;
    for (is_least, axis) in [(x <= y && x <= z, RIGHT), (y <= x && y <= z, UP), (z <= x && z <= y, FORWARD)] {
        if is_least {
            forward = cross(normal, axis);
        }
    }
    let plane = Matrix::trs(-normal * plane.distance, look_with_up(forward, normal), ONE);
    CellFace { plane, adjacent_cell }
}

impl Fracturer {
    pub fn create_cell_planes(
        &self,
        cells: &mut [VoronoiCell],
        settings: &FractureSettings,
        progress: Option<Progress>,
    ) {
        let index_of: HashMap<_, _> = cells.iter().enumerate().map(|(index, cell)| (cell.key, index)).collect();
        let reach = neighbor_reach(settings);
        let count = cells.len();
        for own in 0..count {
            if let Some(progress) = progress {
                let message = format!("Creating cell planes... (cell {}/{count}) ", own + 1);
                progress("Fracturing", &message, own as f32 / count as f32);
            }
            if self.is_fracturing_cancelled() {
                break;
            }
            let VoronoiCell { key: VoronoiCellKey { x, y, z }, center, .. } = cells[own];
            let mut near = Vec::new();
            for x in x - reach..=x + reach {
                for y in y - reach..=y + reach {
                    for z in z - reach..=z + reach {
                        if let Some(index) = index_of.get(&VoronoiCellKey { x, y, z }).filter(|index| **index != own) {
                            let away = center - cells[*index].center;
                            near.push(VoronoiPointDistance { index: *index, distance_squared: dot(away, away) });
                        }
                    }
                }
            }
            sf_runtime::sort(&mut near, &increasing_distance);
            let faces = near.iter().map(|other| face_between(center, cells[other.index].center, other.index)).collect();
            cells[own].faces = faces;
        }
    }

    pub fn compute_plane_dependencies(
        &self,
        cell: &mut VoronoiCell,
        cube: &MeshData,
        tree: Option<&SpaceTree>,
        settings: &FractureSettings,
        progress: Option<Progress>,
    ) {
        if tree.is_some_and(|tree| tree.get_smallest_possible_mesh_data(cell.min, cell.max).is_empty()) {
            cell.faces.clear();
            return;
        }
        let options = SplitOptions {
            force_no_island_generation: true,
            force_no_chunk_connection_info: true,
            force_no_island_connection_info: true,
            force_cap_vertex_soup: true,
            vertices_are_local: true,
            ..SplitOptions::default()
        };
        let mut parts = vec![cube.clone()];
        let mut needed = Vec::new();
        for face in std::mem::take(&mut cell.faces) {
            let mut left = Vec::new();
            let mut cuts_off = false;
            for part in &parts {
                let halves = self.split_mesh_using_plane(part, settings, &options, face.cut(), progress);
                if let Some([positive, negative]) = halves {
                    left.extend(positive);
                    cuts_off |= !negative.is_empty();
                }
            }
            parts = left;
            if parts.is_empty() {
                needed.clear();
                break;
            }
            if cuts_off {
                needed.push(face);
            }
        }
        cell.faces = needed;
        let lower = |own: f32, other: f32| if other < own { other } else { own };
        let higher = |own: f32, other: f32| if other > own { other } else { own };
        (cell.min, cell.max) = (vec3(f32::MAX, f32::MAX, f32::MAX), vec3(f32::MIN, f32::MIN, f32::MIN));
        for MeshData { min, max, .. } in &parts {
            cell.min = vec3(lower(cell.min.x, min.x), lower(cell.min.y, min.y), lower(cell.min.z, min.z));
            cell.max = vec3(higher(cell.max.x, max.x), higher(cell.max.y, max.y), higher(cell.max.z, max.z));
        }
    }

    pub fn compute_cell(
        &self,
        number: usize,
        cell: &VoronoiCell,
        object: &[MeshData],
        tree: Option<&SpaceTree>,
        settings: &FractureSettings,
        progress: Option<Progress>,
    ) -> Vec<MeshData> {
        let mut options = SplitOptions {
            force_no_progress_info: true,
            force_no_island_generation: true,
            ignore_negative_side: true,
            vertices_are_local: true,
            ..SplitOptions::default()
        };
        let mut parts = match tree {
            Some(tree) => tree.get_smallest_possible_mesh_data(cell.min, cell.max).to_vec(),
            None => object.to_vec(),
        };
        for face in &cell.faces {
            options.mesh_connectivity_hash = Some(create_mesh_connectivity_voronoi_hash(number, face.adjacent_cell));
            let mut left = Vec::new();
            for part in &parts {
                let halves = self.split_mesh_using_plane(part, settings, &options, face.cut(), progress);
                if let Some([positive, _]) = halves {
                    self.count_a_split();
                    left.extend(positive);
                }
            }
            parts = left;
        }
        if !settings.generate_islands {
            return parts;
        }
        let islands = |part: &mut MeshData| self.compute_mesh_data_islands(part, true, settings, None);
        parts.iter_mut().flat_map(islands).collect()
    }

    pub(super) fn for_every_cell<Made: Send>(
        &self,
        count: usize,
        settings: &FractureSettings,
        work: impl Fn(usize) -> Made + Sync,
        mut tell: impl FnMut(usize),
    ) -> Vec<Made> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let threads = if settings.voronoi_multithreading { threads } else { 1 };
        let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(count)));
        let work_on = || {
            while !self.is_fracturing_cancelled() {
                let cell = next.fetch_add(1, atomic::Ordering::Relaxed);
                if cell >= count {
                    break;
                }
                let made = work(cell);
                done.lock().expect("no other cell failed").push((cell, made));
            }
        };
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work_on)).collect();
            while !self.is_fracturing_cancelled() && !workers.iter().all(ScopedJoinHandle::is_finished) {
                tell(next.load(atomic::Ordering::Relaxed).min(count));
                std::thread::yield_now();
            }
        });
        let mut done = done.into_inner().expect("no cell failed");
        done.sort_by_key(|(cell, _)| *cell);
        done.into_iter().map(|(_, made)| made).collect()
    }
}
