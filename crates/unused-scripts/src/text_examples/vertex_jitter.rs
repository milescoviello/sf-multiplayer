use sf_physics::math::vec3;

use super::engine::{Engine, Wait};
use super::label::{Label, Layout};
use super::letters::{ONE, corners, flat, letter_of, middle_of};
use super::mathf::{ping_pong, smooth_step};
use super::matrix::Matrix;

const MOST_LETTERS: usize = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VertexAnim {
    pub angle_range: f32,
    pub angle: f32,
    pub speed: f32,
}

#[derive(Clone, Debug)]
pub struct VertexJitter {
    pub angle_multiplier: f32,
    pub speed_multiplier: f32,
    pub curve_scale: f32,
    listens: bool,
    has_text_changed: bool,
    loop_count: i32,
    vertex_anim: Vec<VertexAnim>,
}

impl Default for VertexJitter {
    fn default() -> Self {
        Self {
            angle_multiplier: 1.0,
            speed_multiplier: 1.0,
            curve_scale: 1.0,
            listens: false,
            has_text_changed: false,
            loop_count: 0,
            vertex_anim: vec![],
        }
    }
}

impl VertexJitter {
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
        self.loop_count = 0;
        self.has_text_changed = true;
        let draw = |_| {
            let angle_range = engine.random().between(10.0, 25.0);
            VertexAnim { angle_range, angle: 0.0, speed: engine.random().between(1.0, 3.0) }
        };
        self.vertex_anim = (0..MOST_LETTERS).map(draw).collect();
        label.info.copy_mesh_info_vertex_data();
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
        for index in 0..count {
            let letter = label.info.characters[index];
            if letter.is_visible {
                let anim = self.vertex_anim.get_mut(index)?;
                let along = f64::from(self.loop_count as f32) / 25.0 * f64::from(anim.speed);
                anim.angle = smooth_step(-anim.angle_range, anim.angle_range, ping_pong(along as f32, 1.0));
                self.shake(label, letter.material_reference_index, letter.vertex_index, engine)?;
            }
        }
        for mesh in 0..label.info.meshes.len() {
            let own = &mut label.info.meshes[mesh];
            own.mesh.vertices.clone_from(&own.vertices);
            label.update_geometry(mesh);
        }
        self.loop_count = self.loop_count.wrapping_add(1);
        Some(Wait::Seconds(0.1))
    }

    fn shake(&self, label: &mut Label, material: usize, first: usize, engine: &mut impl Engine) -> Option<()> {
        let before = letter_of(&label.info.cached.get(material)?.vertices, first)?;
        let middle = flat(middle_of(before, 0));
        let x = engine.random().between(-0.25, 0.25);
        let by = vec3(x, engine.random().between(-0.25, 0.25), 0.0);
        let degrees = engine.random().between(-5.0, 5.0) * self.angle_multiplier;
        let turn = engine.turned_by_degrees(vec3(0.0, 0.0, degrees));
        let matrix = Matrix::trs(by * self.curve_scale, turn, ONE);
        for corner in corners(first) {
            label.info.meshes[material].vertices[corner] =
                matrix.multiply_point_3x4(before[corner - first] - middle) + middle;
        }
        Some(())
    }
}
