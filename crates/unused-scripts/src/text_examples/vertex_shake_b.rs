use sf_physics::math::{Quat, Vec3, vec3};

use super::engine::{Engine, Wait};
use super::label::{Label, Layout};
use super::letters::{ONE, corners, middle_of, middle_of_a_line};
use super::matrix::Matrix;
use super::vertex_shake_a::{make_room, show};

#[derive(Clone, Debug)]
pub struct VertexShakeB {
    pub angle_multiplier: f32,
    pub speed_multiplier: f32,
    pub curve_scale: f32,
    listens: bool,
    has_text_changed: bool,
    copy_of_vertices: Vec<Vec<Vec3>>,
}

impl Default for VertexShakeB {
    fn default() -> Self {
        Self {
            angle_multiplier: 1.0,
            speed_multiplier: 1.0,
            curve_scale: 1.0,
            listens: false,
            has_text_changed: false,
            copy_of_vertices: vec![],
        }
    }
}

impl VertexShakeB {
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
        let degrees = engine.random().between(-0.25, 0.25);
        let turn = Matrix::trs(ONE, engine.turned_by_degrees(vec3(0.0, 0.0, degrees)), ONE);
        let line = label.info.lines[line];
        for letter in &label.info.characters[line.first_character_index..=line.last_character_index] {
            if letter.is_visible {
                let to = self.copy_of_vertices.get_mut(letter.material_reference_index)?;
                let to = to.get_mut(corners(letter.vertex_index))?;
                let from = &label.info.meshes[letter.material_reference_index].vertices;
                let of_the_letter = middle_of(from, letter.vertex_index);
                let grow = Matrix::trs(ONE, Quat::IDENTITY, ONE * engine.random().between(0.95, 1.05));
                for (to, corner) in to.iter_mut().zip(corners(letter.vertex_index)) {
                    let grown = grow.multiply_point_3x4(from[corner] - of_the_letter) + of_the_letter;
                    *to = turn.multiply_point_3x4(grown - middle) + middle;
                }
            }
        }
        Some(())
    }
}
