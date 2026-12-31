use sf_physics::math::Vec3;

use super::chunk::{Collider, FracturedChunk, Shape};
use super::fractured_object::ECCAlgorithm;
use crate::ultimate_fracturing::fracture_settings::FractureSettings;
use crate::ultimate_fracturing::vertex_data::Mesh;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SConvexDecompositionInfoInOut {
    pub max_hull_vertices: u32,
    pub max_hulls: u32,
    pub precision: f32,
    pub back_face_distance_factor: f32,
    pub legacy_depth: u32,
    pub normalize_input_mesh: bool,
    pub use_fast_version: bool,
    pub triangle_count: u32,
    pub vertex_count: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SConvexDecompositionHullInfo {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<i32>,
}

pub trait ConvexDecomposition {
    fn init(&mut self, use_multithreading: bool);
    fn do_convex_decomposition(
        &mut self,
        info: &SConvexDecompositionInfoInOut,
        vertices: &[Vec3],
        triangles: &[i32],
        log: &mut dyn FnMut(&str),
    ) -> Option<i32>;
    fn get_hull(&mut self, hull: u32) -> SConvexDecompositionHullInfo;
    fn close(&mut self);
}

pub struct ConcaveColliderInterface<'a, Library> {
    pub library: &'a mut Library,
    pub log: &'a mut dyn FnMut(&str),
}

impl<Library: ConvexDecomposition> ConcaveColliderInterface<'_, Library> {
    pub fn compute_hull(&mut self, chunk: &mut FracturedChunk, settings: &FractureSettings) -> usize {
        let algorithm = settings.concave_collider_algorithm;
        let triangles = self.compute_hull_with(chunk, algorithm, settings);
        if triangles == 0 && algorithm == ECCAlgorithm::Fast {
            return self.compute_hull_with(chunk, ECCAlgorithm::Normal, settings);
        }
        triangles
    }

    fn compute_hull_with(
        &mut self,
        chunk: &mut FracturedChunk,
        algorithm: ECCAlgorithm,
        settings: &FractureSettings,
    ) -> usize {
        const SHARE: f32 = 0.2;
        let triangles = chunk.mesh.triangles.concat();
        let steps = settings.concave_collider_legacy_steps.max(1) as u32;
        let info = SConvexDecompositionInfoInOut {
            max_hull_vertices: settings.concave_collider_max_hull_vertices.max(3) as u32,
            max_hulls: settings.concave_collider_max_hulls as u32,
            precision: SHARE,
            back_face_distance_factor: SHARE,
            legacy_depth: if algorithm == ECCAlgorithm::Legacy { steps } else { 0 },
            normalize_input_mesh: false,
            use_fast_version: algorithm == ECCAlgorithm::Fast,
            triangle_count: triangles.len() as u32 / 3,
            vertex_count: chunk.mesh.vertices.len() as u32,
        };
        self.library.init(true);
        let hulls = self.library.do_convex_decomposition(&info, &chunk.mesh.vertices, &triangles, self.log);
        let mut made = 0;
        for hull in 0..hulls.unwrap_or(0).max(0) as u32 {
            let SConvexDecompositionHullInfo { vertices, triangles } = self.library.get_hull(hull);
            if triangles.is_empty() {
                continue;
            }
            made += triangles.len() / 3;
            let uv = vec![[0.0; 2]; vertices.len()];
            let mesh = Mesh { vertices, uv, triangles: vec![triangles], ..Mesh::default() };
            chunk.hulls.push((mesh, Collider::trigger(Shape::Hull)));
        }
        self.library.close();
        made
    }
}
