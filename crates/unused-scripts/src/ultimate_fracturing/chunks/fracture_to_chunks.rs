use std::collections::VecDeque;

use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object};

use super::chunk::Rigidbody;
use super::concave_collider::{ConcaveColliderInterface, ConvexDecomposition};
use super::create::{Source, create_new_split_game_object};
use super::fractured_object::{EFracturePattern, FracturedObject, SingleMesh, Surroundings};
use crate::text_examples::matrix::Matrix;
use crate::ultimate_fracturing::fracturer::{Fracturer, Progress};
use crate::ultimate_fracturing::mesh_data::{MeshData, Place, decreasing_size};
use crate::ultimate_fracturing::planes::get_random_plane_split_matrix;
use crate::ultimate_fracturing::space_tree::SpaceTree;
use crate::ultimate_fracturing::split::SplitOptions;
use crate::ultimate_fracturing::voronoi::create_cells;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);

fn tell(progress: Option<Progress>, message: &str, share: f32) {
    if let Some(progress) = progress {
        progress("Fracturing", message, share);
    }
}

impl FracturedObject {
    fn take_the_place_of(&mut self, source: &mut Source) {
        self.object = self.object.moved_to(&source.object.place());
        source.is_active = false;
    }
}

impl Fracturer {
    pub fn fracture_to_chunks(
        &self,
        object: &mut FracturedObject,
        source: &mut Source,
        positions_on_source: bool,
        around: &mut impl Surroundings,
        library: &mut impl ConvexDecomposition,
        progress: Option<Progress>,
    ) -> bool {
        object.source_layer = Some(source.layer);
        let is_done = match object.settings.fracture_pattern {
            EFracturePattern::Bsp => {
                self.fracture_to_chunks_bsp(object, source, positions_on_source, around, library, progress)
            }
            EFracturePattern::Voronoi => {
                self.fracture_to_chunks_voronoi(object, source, positions_on_source, around, library, progress)
            }
        };
        object.single_mesh_object = None;
        if is_done && !self.is_fracturing_cancelled() {
            object.on_create_fractured_object(around);
            let Transform { position, rotation } = object.object.place();
            let place = Local { position, rotation, scale: source.object.own().scale };
            object.single_mesh_object =
                source.mesh.clone().zip(source.renderer.clone()).map(|(mesh, renderer)| SingleMesh {
                    name: format!("@{} (single mesh)", object.name),
                    mesh,
                    local: object.object.taking_in(&Object::world().holding(place)),
                    renderer,
                });
        }
        is_done
    }

    fn islands_of(
        &self,
        mut mesh: MeshData,
        object: &FracturedObject,
        source: &Source,
        vertices_are_local: bool,
        progress: Option<Progress>,
    ) -> Option<Vec<MeshData>> {
        let settings = &object.settings;
        let Some(combined) = &source.combined else {
            return Some(self.compute_mesh_data_islands(&mut mesh, vertices_are_local, settings, progress));
        };
        let parts = combined(if vertices_are_local { &object.object } else { &source.object });
        let mut all = Vec::new();
        for part in &parts {
            let place = Matrix::of(&object.object).multiply(&part.local);
            let mut own =
                MeshData::of_mesh(source.place(), &part.mesh, Some(&part.materials), Some(&place), None, true);
            all.extend(self.compute_mesh_data_islands(&mut own, vertices_are_local, settings, progress));
        }
        if settings.generate_chunk_connection_info {
            let tells = progress.map(|progress| {
                move |share: f32| progress("Fracturing", "Processing combined object chunks connectivity...", share)
            });
            let tells = tells.as_ref().map(|tells| tells as &dyn Fn(f32));
            self.connect_all(&mut all, vertices_are_local, settings, tells)?;
        }
        Some(all)
    }

    fn fracture_to_chunks_bsp(
        &self,
        object: &mut FracturedObject,
        source: &mut Source,
        positions_on_source: bool,
        around: &mut impl Surroundings,
        library: &mut impl ConvexDecomposition,
        progress: Option<Progress>,
    ) -> bool {
        let Some(mesh) = source.mesh.clone() else { return false };
        self.begin();
        tell(progress, "Initializing...", 0.0);
        object.begin_anew(&mesh, around);
        let close = source.closed_sub_mesh(object.split_sub_mesh_index, object.settings.split_material);
        let (own_place, source_place) = (object.object.place(), source.object.place());
        source.object = source.object.moved_to(&Transform { position: Vec3::ZERO, ..source_place });
        object.object = object.object.moved_to(&source.object.place());
        let place = Matrix::of(&source.object);
        let mesh = MeshData::of_mesh(source.place(), &mesh, source.materials(), Some(&place), close, true);
        let parts = if object.settings.generate_islands {
            let Some(islands) = self.islands_of(mesh, object, source, false, progress) else { return false };
            islands
        } else {
            vec![mesh]
        };
        let meshes = self.split_until_enough(parts, object, source, around, progress);
        if !self.is_fracturing_cancelled() {
            for (place, mesh) in meshes.iter().enumerate() {
                let name = format!("{}{}", source.name, place + 1);
                let chunk = create_new_split_game_object(source, object, name, true, mesh, around);
                object.chunk_mut(chunk).rigidbody = Some(Rigidbody::STILL);
            }
            self.finish_the_chunks(object, &meshes, progress);
        }
        if object.settings.always_compute_colliders {
            let mut hulls = ConcaveColliderInterface { library, log: &mut |message| around.log(message) };
            self.compute_chunk_colliders(object, &mut hulls, progress);
        }
        source.object = source.object.moved_to(&source_place);
        if positions_on_source {
            object.take_the_place_of(source);
        } else {
            object.object = object.object.moved_to(&own_place);
        }
        !self.is_fracturing_cancelled()
    }

    fn finish_the_chunks(&self, object: &mut FracturedObject, meshes: &[MeshData], progress: Option<Progress>) {
        if object.settings.generate_chunk_connection_info {
            self.compute_chunk_connections(object, meshes, progress);
        }
        object.compute_chunks_relative_volume();
        object.compute_chunks_mass(object.settings.total_mass);
        object.compute_support_plane_intersections();
    }

    fn split_until_enough(
        &self,
        parts: Vec<MeshData>,
        object: &FracturedObject,
        source: &Source,
        around: &mut impl Surroundings,
        progress: Option<Progress>,
    ) -> Vec<MeshData> {
        let settings = &object.settings;
        let total = settings.generate_num_chunks;
        let mut depths = VecDeque::from(vec![0; parts.len()]);
        let mut open = VecDeque::from(parts);
        let mut count = 1;
        while open.len() < total && !self.is_fracturing_cancelled() {
            let mesh = open.pop_front().expect("something is left to split");
            let depth = depths.pop_front().expect("every mesh has a depth");
            let depth_text =
                if settings.generate_islands { ": size ordered traversal".to_owned() } else { format!("{depth}") };
            let message = format!("Computing chunk {}/{total} (Depth {depth_text})", count + 1);
            tell(progress, &message, (count as f32 / total as f32).clamp(0.0, 1.0));
            let rotation = source.object.place().rotation;
            let (plane, axis) = get_random_plane_split_matrix(&mesh, settings, rotation, around.random());
            let [up, right] = [vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0)].map(|way| plane.multiply_vector(way));
            let cut = [up, right, plane.multiply_point_3x4(Vec3::ZERO)];
            let halves = self.split_mesh_using_plane(&mesh, settings, &SplitOptions::default(), cut, progress);
            if let Some(halves) = halves {
                self.count_a_split();
                open.extend(halves.into_iter().flatten());
                depths.extend([depth + 1; 2]);
            }
            if settings.generate_islands {
                let order = |a: &MeshData, b: &MeshData| decreasing_size(axis, a, b).cmp(&0);
                sf_runtime::sort(open.make_contiguous(), &order);
            }
            count = open.len();
        }
        open.into()
    }

    fn fracture_to_chunks_voronoi(
        &self,
        object: &mut FracturedObject,
        source: &mut Source,
        positions_on_source: bool,
        around: &mut impl Surroundings,
        library: &mut impl ConvexDecomposition,
        progress: Option<Progress>,
    ) -> bool {
        let Some(mesh) = source.mesh.clone() else { return false };
        self.begin();
        tell(progress, "Initializing...", 0.0);
        object.begin_anew(&mesh, around);
        let close = source.closed_sub_mesh(object.split_sub_mesh_index, object.settings.split_material);
        let mesh = MeshData::of_mesh(source.place(), &mesh, source.materials(), None, close, true);
        let Some(mut meshes) = self.voronoi_parts(mesh, object, source, around, progress) else { return false };
        if !self.is_fracturing_cancelled() {
            let size = source.object.own().scale;
            for (place, mesh) in meshes.iter_mut().enumerate() {
                let middle = mesh.place.position.multiply(size);
                for own in &mut mesh.vertex_data {
                    own.vertex = own.vertex.multiply(size) - middle;
                }
                mesh.place = Place {
                    position: object.object.point(middle),
                    rotation: object.object.place().rotation,
                    scale: object.object.own().scale,
                };
                let name = format!("{}{}", source.name, place + 1);
                let chunk = create_new_split_game_object(source, object, name, false, mesh, around);
                object.chunk_mut(chunk).rigidbody = Some(Rigidbody::STILL);
                let chunk = object.place_of(object.chunk(chunk));
                for own in &mut mesh.vertex_data {
                    own.vertex = chunk.point(own.vertex);
                }
            }
            self.finish_the_chunks(object, &meshes, progress);
        }
        if object.settings.always_compute_colliders && !self.is_fracturing_cancelled() {
            let mut hulls = ConcaveColliderInterface { library, log: &mut |message| around.log(message) };
            self.compute_chunk_colliders(object, &mut hulls, progress);
        }
        if positions_on_source {
            object.take_the_place_of(source);
        }
        !self.is_fracturing_cancelled()
    }

    fn voronoi_parts(
        &self,
        mesh: MeshData,
        object: &FracturedObject,
        source: &Source,
        around: &mut impl Surroundings,
        progress: Option<Progress>,
    ) -> Option<Vec<MeshData>> {
        const SUBDIVISIONS: usize = 8;
        let settings = &object.settings;
        let tree = settings
            .voronoi_volume_optimization
            .then(|| SpaceTree::build_space_tree(self, &mesh, SUBDIVISIONS, settings, progress))
            .flatten();
        let mut cells = create_cells(&mesh, settings, around.random());
        self.create_cell_planes(&mut cells, settings, progress);
        let place = Place { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: ONE };
        let cube = MeshData::create_box_mesh_data(place, mesh.min, mesh.max);
        let count = cells.len();
        let mut told = None;
        let limited = |number: usize| {
            let mut cell = cells[number].clone();
            self.compute_plane_dependencies(&mut cell, &cube, tree.as_ref(), settings, progress);
            cell
        };
        let cells = self.for_every_cell(count, settings, limited, |cell| {
            if told.replace(cell) != Some(cell) {
                let message = format!("Finding cell plane dependencies... (cell {}/{count}) ", cell + 1);
                tell(progress, &message, cell as f32 / count as f32);
            }
        });
        if self.is_fracturing_cancelled() {
            return Some(vec![]);
        }
        let parts =
            if settings.generate_islands { self.islands_of(mesh, object, source, true, progress)? } else { vec![mesh] };
        if count == 1 {
            return Some(parts);
        }
        let work = |number: usize| self.compute_cell(number, &cells[number], &parts, tree.as_ref(), settings, progress);
        let made = self.for_every_cell(count, settings, work, |cell| {
            let share = (cell as f32 / count as f32).clamp(0.0, 1.0);
            tell(progress, &format!("Computing cell {cell}/{count}"), share);
        });
        Some(made.into_iter().flatten().collect())
    }
}
