use sf_maps::Curve;
use sf_physics::math::vec3;

use super::engine::{Engine, Wait};
use super::label::{Label, Layout};
use super::letters::{corners, follow_the_curve, has_the_same_second_key, waves};
use super::mathf::equals;
use super::warp_text_example::middle_between;

#[derive(Clone, Debug)]
pub struct SkewTextExample {
    pub vertex_curve: Curve,
    pub curve_scale: f32,
    pub shear_amount: f32,
    old_curve_scale: f32,
    old_shear_value: f32,
    old_curve: Curve,
}

impl Default for SkewTextExample {
    fn default() -> Self {
        Self {
            vertex_curve: waves(),
            curve_scale: 1.0,
            shear_amount: 1.0,
            old_curve_scale: 0.0,
            old_shear_value: 0.0,
            old_curve: Curve::default(),
        }
    }
}

impl SkewTextExample {
    pub fn start(&mut self, label: &mut Label, layout: &mut impl Layout, engine: &mut impl Engine) -> Wait {
        label.have_properties_changed = true;
        self.curve_scale *= 10.0;
        self.old_curve_scale = self.curve_scale;
        self.old_shear_value = self.shear_amount;
        self.old_curve = self.vertex_curve.clone();
        self.warp_text(label, layout, engine)
    }

    fn is_as_before(&self, label: &Label) -> bool {
        !label.have_properties_changed
            && equals(self.old_curve_scale, self.curve_scale)
            && has_the_same_second_key(&self.old_curve, &self.vertex_curve)
            && equals(self.old_shear_value, self.shear_amount)
    }

    pub fn warp_text(&mut self, label: &mut Label, layout: &mut impl Layout, engine: &mut impl Engine) -> Wait {
        while !self.is_as_before(label) {
            self.old_curve_scale = self.curve_scale;
            self.old_curve = self.vertex_curve.clone();
            self.old_shear_value = self.shear_amount;
            layout.force_mesh_update(label);
            if label.info.character_count > 0 {
                self.skew(label, engine);
                label.update_vertex_data();
                break;
            }
        }
        Wait::Frame
    }

    fn skew(&self, label: &mut Label, engine: &impl Engine) {
        let shear = f64::from(self.shear_amount * 0.01);
        for index in 0..label.info.character_count {
            let letter = label.info.characters[index];
            if letter.is_visible {
                let own = &label.info.meshes[letter.material_reference_index].vertices;
                let x = middle_between(own[letter.vertex_index].x, own[letter.vertex_index + 2].x);
                let foot = vec3(x, letter.base_line, 0.0);
                let aside = |high: f32, low: f32| (shear * (f64::from(high) - f64::from(low))) as f32;
                let top = aside(letter.top_right.y, letter.base_line);
                let bottom = -aside(letter.base_line, letter.bottom_right.y);
                let matrix = follow_the_curve(label, &self.vertex_curve, self.curve_scale, x, engine);
                let vertices = &mut label.info.meshes[letter.material_reference_index].vertices;
                for (corner, aside) in corners(letter.vertex_index).zip([bottom, top, top, bottom]) {
                    let leaning = vertices[corner] - foot + vec3(aside, 0.0, 0.0);
                    vertices[corner] = matrix.multiply_point_3x4(leaning) + foot;
                }
            }
        }
    }
}
