use sf_physics::math::{Vec3, vec3};
use sf_physics::script::product;

use super::engine::{Engine, Wait};
use super::label::{Label, Layout};
use super::letters::{ONE, corners, middle_of_a_line};
use super::matrix::Matrix;

#[derive(Clone, Debug)]
pub struct VertexShakeA {
    pub angle_multiplier: f32,
    pub speed_multiplier: f32,
    pub scale_multiplier: f32,
    pub rotation_multiplier: f32,
    listens: bool,
    has_text_changed: bool,
    copy_of_vertices: Vec<Vec<Vec3>>,
}

impl Default for VertexShakeA {
    fn default() -> Self {
        Self {
            angle_multiplier: 1.0,
            speed_multiplier: 1.0,
            scale_multiplier: 1.0,
            rotation_multiplier: 1.0,
            listens: false,
            has_text_changed: false,
            copy_of_vertices: vec![],
        }
    }
}

impl VertexShakeA {
    pub fn on_enable(&mut self) {
        self.listens = true;
    }

    pub fn on_disable(&mut self) {
        self.listens = false;
    }

    pub fn listens(&self) -> bool {
        self.listens
    }

    pub fn on_text_changed(&mut self) {
        self.has_text_changed = true;
    }

    pub fn start(&mut self, label: &mut Label, layout: &mut impl Layout, engine: &mut impl Engine) -> Option<Wait> {
        layout.force_mesh_update(label);
        self.copy_of_vertices.clear();
        self.has_text_changed = true;
        self.animate_vertex_colors(label, engine)
    }

    pub fn animate_vertex_colors(&mut self, label: &mut Label, engine: &mut impl Engine) -> Option<Wait> {
        if std::mem::take(&mut self.has_text_changed) {
            make_room(&mut self.copy_of_vertices, label);
        }
        if label.info.character_count == 0 {
            return Some(Wait::Seconds(0.25));
        }
        for line in 0..label.info.line_count {
            self.shake(label, line, engine)?;
        }
        show(&self.copy_of_vertices, label)?;
        Some(Wait::Seconds(0.1))
    }

    fn shake(&mut self, label: &Label, line: usize, engine: &mut impl Engine) -> Option<()> {
        let middle = middle_of_a_line(label, line);
        let degrees = engine.random().between(-0.25, 0.25) * self.rotation_multiplier;
        let turn = engine.turned_by_degrees(vec3(0.0, 0.0, degrees));
        let more = product([0.001, self.scale_multiplier]);
        let (least, most) = ((f64::from(0.995_f32) - more) as f32, (f64::from(1.005_f32) + more) as f32);
        let line = label.info.lines[line];
        for letter in &label.info.characters[line.first_character_index..=line.last_character_index] {
            if letter.is_visible {
                let to = self.copy_of_vertices.get_mut(letter.material_reference_index)?;
                let to = to.get_mut(corners(letter.vertex_index))?;
                let matrix = Matrix::trs(ONE, turn, ONE * engine.random().between(least, most));
                let from = &label.info.meshes[letter.material_reference_index].vertices;
                for (to, corner) in to.iter_mut().zip(corners(letter.vertex_index)) {
                    *to = matrix.multiply_point_3x4(from[corner] - middle) + middle;
                }
            }
        }
        Some(())
    }
}

pub(super) fn make_room(copy: &mut Vec<Vec<Vec3>>, label: &Label) {
    if copy.len() < label.info.meshes.len() {
        *copy = vec![vec![]; label.info.meshes.len()];
    }
    for (copy, own) in copy.iter_mut().zip(&label.info.meshes) {
        *copy = vec![Vec3::ZERO; own.vertices.len()];
    }
}

pub(super) fn show(copy: &[Vec<Vec3>], label: &mut Label) -> Option<()> {
    for mesh in 0..label.info.meshes.len() {
        label.info.meshes[mesh].mesh.vertices.clone_from(copy.get(mesh)?);
        label.update_geometry(mesh);
    }
    Some(())
}
