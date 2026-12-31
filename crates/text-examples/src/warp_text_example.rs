use sf_maps::Curve;
use sf_physics::math::vec3;

use crate::engine::{Engine, Wait};
use crate::label::{Label, Layout};
use crate::letters::{corners, follow_the_curve, has_the_same_second_key, waves};
use crate::mathf::equals;

#[derive(Clone, Debug)]
pub struct WarpTextExample {
    pub vertex_curve: Curve,
    pub angle_multiplier: f32,
    pub speed_multiplier: f32,
    pub curve_scale: f32,
    old_curve_scale: f32,
    old_curve: Curve,
}

impl Default for WarpTextExample {
    fn default() -> Self {
        Self {
            vertex_curve: waves(),
            angle_multiplier: 1.0,
            speed_multiplier: 1.0,
            curve_scale: 1.0,
            old_curve_scale: 0.0,
            old_curve: Curve::default(),
        }
    }
}

impl WarpTextExample {
    pub fn start(&mut self, label: &mut Label, layout: &mut impl Layout, engine: &mut impl Engine) -> Wait {
        label.have_properties_changed = true;
        self.curve_scale *= 10.0;
        self.old_curve_scale = self.curve_scale;
        self.old_curve = self.vertex_curve.clone();
        self.warp_text(label, layout, engine)
    }

    fn is_as_before(&self, label: &Label) -> bool {
        !label.have_properties_changed
            && equals(self.old_curve_scale, self.curve_scale)
            && has_the_same_second_key(&self.old_curve, &self.vertex_curve)
    }

    pub fn warp_text(&mut self, label: &mut Label, layout: &mut impl Layout, engine: &mut impl Engine) -> Wait {
        while !self.is_as_before(label) {
            self.old_curve_scale = self.curve_scale;
            self.old_curve = self.vertex_curve.clone();
            layout.force_mesh_update(label);
            if label.info.character_count > 0 {
                self.warp(label, engine);
                label.update_vertex_data();
                return Wait::Seconds(0.025);
            }
        }
        Wait::Frame
    }

    fn warp(&self, label: &mut Label, engine: &impl Engine) {
        for index in 0..label.info.character_count {
            let letter = label.info.characters[index];
            if letter.is_visible {
                let own = &label.info.meshes[letter.material_reference_index].vertices;
                let x = middle_between(own[letter.vertex_index].x, own[letter.vertex_index + 2].x);
                let foot = vec3(x, letter.base_line, 0.0);
                let matrix = follow_the_curve(label, &self.vertex_curve, self.curve_scale, x, engine);
                for vertex in
                    &mut label.info.meshes[letter.material_reference_index].vertices[corners(letter.vertex_index)]
                {
                    *vertex = matrix.multiply_point_3x4(*vertex - foot) + foot;
                }
            }
        }
    }
}

pub(crate) fn middle_between(one: f32, other: f32) -> f32 {
    f64::midpoint(f64::from(one), f64::from(other)) as f32
}
