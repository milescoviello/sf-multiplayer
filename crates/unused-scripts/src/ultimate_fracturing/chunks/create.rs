use sf_maps::UnityRandom;
use sf_physics::math::{Transform, vec3};
use sf_physics::script::{length, turn_vector};
use sf_physics::unity::Object;

use super::chunk::{AdjacencyInfo, FracturedChunk, Look, Renderer};
use super::fractured_object::{EFracturePattern, FracturedObject, Surroundings};
use crate::text_examples::matrix::Matrix;
use crate::ultimate_fracturing::engine::{Bounds, approximately};
use crate::ultimate_fracturing::fracturer::{Fracturer, Progress};
use crate::ultimate_fracturing::mesh_data::{MeshData, Place};
use crate::ultimate_fracturing::split::SplitOptions;
use crate::ultimate_fracturing::vertex_data::Mesh;

pub struct CombinedPart {
    pub mesh: Mesh,
    pub materials: Vec<Option<usize>>,
    pub local: Matrix,
}

pub type CombinedParts = Box<dyn Fn(&Object) -> Vec<CombinedPart>>;

pub struct Source {
    pub name: String,
    pub object: Object,
    pub layer: i32,
    pub mesh: Option<Mesh>,
    pub renderer: Option<Renderer>,
    pub combined: Option<CombinedParts>,
    pub split_sub_mesh_index: Option<i32>,
    pub is_active: bool,
}

impl Source {
    pub(super) fn place(&self) -> Place {
        let Transform { position, rotation } = self.object.place();
        Place { position, rotation, scale: self.object.own().scale }
    }

    pub(super) fn materials(&self) -> Option<&[Option<usize>]> {
        self.renderer.as_ref().map(|renderer| renderer.materials.as_slice())
    }

    pub(super) fn closed_sub_mesh(&self, known: Option<i32>, split_material: Option<usize>) -> Option<usize> {
        let known = known.and_then(|index| usize::try_from(index).ok());
        let is_closed = |renderer: &Renderer| renderer.materials.first().copied().flatten() == split_material;
        known.or_else(|| self.renderer.as_ref().is_some_and(is_closed).then_some(0))
    }
}

impl FracturedObject {
    pub(super) fn begin_anew(&mut self, mesh: &Mesh, around: &mut impl Surroundings) {
        self.chunks.clear();
        let bounds = Bounds::of(&mesh.vertices);
        self.decompose_radius = length(bounds.max() - bounds.min());
        *around.random() = UnityRandom::new(self.settings.random_seed);
    }
}

pub(super) fn create_new_split_game_object(
    source: &Source,
    object: &mut FracturedObject,
    name: String,
    transforms_back_to_local: bool,
    mesh: &MeshData,
    around: &mut impl Surroundings,
) -> usize {
    let Place { position, rotation, scale } = mesh.place;
    let local = object.object.local(&Transform { position, rotation }, scale);
    let to_local = Matrix::of(&object.object.holding(local)).inverse();
    let filled = mesh.fill_mesh_filter(transforms_back_to_local.then_some(&to_local));
    let mut materials = mesh.materials.clone();
    if materials.len() < mesh.indices.len() {
        materials.resize(mesh.indices.len(), None);
        materials[mesh.indices.len() - 1] = object.settings.split_material;
    }
    let look = source.renderer.as_ref().map_or_else(Look::default, |renderer| renderer.look);
    let renderer = Renderer { is_enabled: false, is_visible: false, materials, look };
    let mut chunk = FracturedChunk::new(name, filled, local, renderer);
    chunk.layer = object.source_layer.unwrap_or(object.layer);
    let color = [0; 3].map(|_| around.random().value());
    chunk.on_create_from_fractured_object(mesh.split_close_sub_mesh.map_or(-1, |index| index as i32), color);
    object.chunks.push(Some(chunk));
    object.chunks.len() - 1
}

impl Fracturer {
    pub fn split_game_object_using_plane(
        &self,
        own: &Source,
        object: &mut FracturedObject,
        options: &SplitOptions,
        plane: &Object,
        around: &mut impl Surroundings,
        progress: Option<Progress>,
    ) -> Option<[Vec<usize>; 2]> {
        let mesh = own.mesh.as_ref()?;
        object.begin_anew(mesh, around);
        let close = own.closed_sub_mesh(own.split_sub_mesh_index, object.settings.split_material);
        let materials = object.renderer.as_ref().map(|renderer| renderer.materials.as_slice());
        let is_local = options.vertices_are_local;
        let own_to_world = Matrix::of(&own.object);
        let mesh = MeshData::of_mesh(own.place(), mesh, materials, (!is_local).then_some(&own_to_world), close, true);
        let Transform { position, rotation } = plane.place();
        let [up, right] = [vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0)].map(|way| turn_vector(rotation, way));
        let halves = self.split_mesh_using_plane(&mesh, &object.settings, options, [up, right, position], progress)?;
        let mut create = |half: &Vec<MeshData>, side: usize| -> Vec<usize> {
            let made = half.iter().enumerate().map(|(place, mesh)| {
                let number = if half.len() > 1 { format!("({place})") } else { String::new() };
                let name = format!("{}{side}{number}", own.name);
                create_new_split_game_object(own, object, name, !is_local, mesh, around)
            });
            made.collect()
        };
        let positive = create(&halves[0], 0);
        Some([positive, create(&halves[1], 1)])
    }

    pub(super) fn compute_chunk_connections(
        &self,
        object: &mut FracturedObject,
        meshes: &[MeshData],
        progress: Option<Progress>,
    ) {
        let settings = object.settings;
        let is_split_by_planes = settings.fracture_pattern == EFracturePattern::Bsp;
        let least = settings.chunk_connection_min_area;
        for (own, mesh) in meshes.iter().enumerate() {
            if let Some(progress) = progress {
                progress("Fracturing", "Computing connections...", own as f32 / meshes.len() as f32);
            }
            if self.is_fracturing_cancelled() {
                break;
            }
            let others = meshes.iter().enumerate().filter(|(chunk, _)| *chunk != own);
            let touching = others.filter_map(|(chunk, other)| {
                let area = mesh.get_shared_faces_area(other, is_split_by_planes)?;
                (area >= least || approximately(least, 0.0)).then_some(AdjacencyInfo { chunk, area })
            });
            object.chunk_mut(own).adjacent_chunks = touching.collect();
        }
    }
}
