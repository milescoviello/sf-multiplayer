use sf_physics::math::{Quat, Vec3};
use sf_runtime::sort;

use super::engine::{Engine, Wait};
use super::label::{Label, Layout};
use super::letters::{ONE, corners, flat, letter_of, middle_of};
use super::matrix::Matrix;

#[derive(Clone, Debug)]
pub struct VertexZoom {
    pub angle_multiplier: f32,
    pub speed_multiplier: f32,
    pub curve_scale: f32,
    listens: bool,
    has_text_changed: bool,
}

impl Default for VertexZoom {
    fn default() -> Self {
        Self { angle_multiplier: 1.0, speed_multiplier: 1.0, curve_scale: 1.0, listens: false, has_text_changed: false }
    }
}

impl VertexZoom {
    pub fn on_enable(&mut self) {
        self.listens = true;
    }

    pub fn on_disable(&mut self) {
        self.listens = false;
    }

    pub fn listens(&self) -> bool {
        self.listens
    }

    pub fn on_text_changed(&mut self, is_its_own: bool) {
        self.has_text_changed |= is_its_own;
    }

    pub fn start(&mut self, label: &mut Label, layout: &mut impl Layout, engine: &mut impl Engine) -> Option<Wait> {
        layout.force_mesh_update(label);
        label.info.copy_mesh_info_vertex_data();
        self.has_text_changed = true;
        self.animate_vertex_colors(label, engine)
    }

    pub fn animate_vertex_colors(&mut self, label: &mut Label, engine: &mut impl Engine) -> Option<Wait> {
        if std::mem::take(&mut self.has_text_changed) {
            label.info.copy_mesh_info_vertex_data();
        }
        let count = label.info.character_count;
        if count == 0 {
            return Some(Wait::Seconds(0.25));
        }
        let mut scales = vec![];
        for index in 0..count {
            let letter = label.info.characters[index];
            if letter.is_visible {
                scales.push(zoom(label, letter.material_reference_index, letter.vertex_index, engine)?);
            }
        }
        let mut order: Vec<usize> = (0..scales.len()).collect();
        for mesh in 0..label.info.meshes.len() {
            sort(&mut order, &|a: &usize, b: &usize| compare_the_scales(&scales, *a, *b));
            let own = &mut label.info.meshes[mesh];
            own.sort_geometry(&order);
            own.mesh.vertices.clone_from(&own.vertices);
            own.mesh.uv.clone_from(&own.uvs0);
            own.mesh.colors32.clone_from(&own.colors32);
            label.update_geometry(mesh);
        }
        Some(Wait::Seconds(0.1))
    }
}

fn compare_the_scales(scales: &[f32], a: usize, b: usize) -> std::cmp::Ordering {
    scales[a].total_cmp(&scales[b])
}

fn zoom(label: &mut Label, material: usize, first: usize, engine: &mut impl Engine) -> Option<f32> {
    let (before, own) = (label.info.cached.get(material)?, &mut label.info.meshes[material]);
    let middle = flat(middle_of(letter_of(&before.vertices, first)?, 0));
    let scale = engine.random().between(1.0, 1.5);
    let matrix = Matrix::trs(Vec3::ZERO, Quat::IDENTITY, ONE * scale);
    for corner in corners(first) {
        own.vertices[corner] = matrix.multiply_point_3x4(before.vertices[corner] - middle) + middle;
        own.uvs0[corner] = before.uvs0[corner];
        own.colors32[corner] = before.colors32[corner];
    }
    Some(scale)
}
