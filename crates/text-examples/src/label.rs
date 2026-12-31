use sf_physics::math::Vec3;

use crate::color::{Tone, WHITE};
use crate::mathf::equals;
use crate::text_info::{MeshInfo, TextInfo};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alignment {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Center,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub vertices: bool,
    pub uv0: bool,
    pub uv2: bool,
    pub colors32: bool,
}

impl Parts {
    pub const ALL: Self = Self { vertices: true, uv0: true, uv2: true, colors32: true };
    pub const COLORS32: Self = Self { vertices: false, uv0: false, uv2: false, colors32: true };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    pub name: String,
    pub material: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub center: Vec3,
    pub extents: Vec3,
}

impl Bounds {
    pub fn min(&self) -> Vec3 {
        self.center - self.extents
    }

    pub fn max(&self) -> Vec3 {
        self.center + self.extents
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub font: Option<Font>,
    pub font_shared_material: Option<String>,
    pub font_size: f32,
    pub alignment: Alignment,
    pub color: Tone,
    pub margin: [f32; 4],
    pub pivot: [f32; 2],
    pub size_delta: [f32; 2],
    pub enable_word_wrapping: bool,
    pub extra_padding: bool,
    pub is_overlay: bool,
    pub is_orthographic: bool,
    pub auto_size_text_container: bool,
    pub max_visible_characters: usize,
    pub have_properties_changed: bool,
    pub bounds: Bounds,
    pub info: TextInfo,
    pub(crate) written: Option<String>,
    pub(crate) old_text: Option<String>,
    pub(crate) old_numbers: [f32; 3],
}

impl Default for Label {
    fn default() -> Self {
        Self {
            text: String::new(),
            font: None,
            font_shared_material: None,
            font_size: 36.0,
            alignment: Alignment::default(),
            color: WHITE,
            margin: [0.0; 4],
            pivot: [0.5; 2],
            size_delta: [0.0; 2],
            enable_word_wrapping: false,
            extra_padding: false,
            is_overlay: false,
            is_orthographic: false,
            auto_size_text_container: false,
            max_visible_characters: 99_999,
            have_properties_changed: false,
            bounds: Bounds::default(),
            info: TextInfo::default(),
            written: None,
            old_text: None,
            old_numbers: [0.0; 3],
        }
    }
}

pub trait Layout {
    fn force_mesh_update(&mut self, label: &mut Label);
    fn preferred_size(&mut self, label: &Label) -> [f32; 2];
}

const NO_NUMBER: f32 = 255.0;

impl Label {
    pub fn with_the_font(font: Option<Font>) -> Self {
        let mut own = Self::default();
        if let Some(font) = font {
            own.set_font(font);
        }
        own
    }

    pub fn set_font(&mut self, font: Font) {
        self.font_shared_material = Some(font.material.clone());
        self.font = Some(font);
    }

    pub fn set_text(&mut self, text: &str) {
        if self.text != text {
            text.clone_into(&mut self.text);
            self.old_text = Some(text.to_owned());
            self.written = None;
        }
    }

    pub fn set_text_with(&mut self, text: &str, numbers: [f32; 3]) {
        if self.old_text.as_deref() == Some(text)
            && self.old_numbers.iter().zip(&numbers).all(|(one, other)| equals(*one, *other))
        {
            return;
        }
        self.old_text = Some(text.to_owned());
        self.old_numbers = [self.old_numbers[0], NO_NUMBER, NO_NUMBER];
        let mut written = String::new();
        let mut decimals = 0;
        let mut letters = text.chars();
        while let Some(letter) = letters.next() {
            if letter != '{' {
                written.push(letter);
                continue;
            }
            let index = letters.next().and_then(|own| own.to_digit(10)).map(|index| index as usize);
            if letters.next() == Some(':') {
                decimals = letters.next().and_then(|own| own.to_digit(10)).unwrap_or(0);
                letters.next();
            }
            if let Some((index, number)) = index.and_then(|index| Some((index, *numbers.get(index)?))) {
                self.old_numbers[index] = number;
                write_a_number(&mut written, number, decimals);
            }
        }
        self.written = Some(written);
    }

    pub fn shown(&self) -> &str {
        self.written.as_deref().unwrap_or(&self.text)
    }

    pub fn update_geometry(&mut self, mesh: usize) {
        self.info.meshes[mesh].mesh.recalculate_bounds();
    }

    pub fn update_the_parts(&mut self, parts: Parts) {
        for own in self.info.meshes.iter_mut().take(self.info.material_count) {
            if parts.vertices {
                own.mesh.vertices.clone_from(&own.vertices);
            }
            if parts.uv0 {
                own.mesh.uv.clone_from(&own.uvs0);
            }
            if parts.uv2 {
                own.mesh.uv2.clone_from(&own.uvs2);
            }
            if parts.colors32 {
                own.mesh.colors32.clone_from(&own.colors32);
            }
            own.mesh.recalculate_bounds();
        }
    }

    pub fn update_vertex_data(&mut self) {
        self.info.meshes.iter_mut().take(self.info.material_count).skip(1).for_each(MeshInfo::clear_unused_vertices);
        self.update_the_parts(Parts::ALL);
    }
}

const HALF_OF_THE_LAST_PLACE: [f32; 10] = [0.5, 0.05, 0.005, 0.0005, 5e-5, 5e-6, 5e-7, 5e-8, 5e-9, 5e-10];

fn write_a_number(written: &mut String, number: f32, decimals: u32) {
    if number < 0.0 {
        written.push('-');
    }
    let mut rest = number.abs() + HALF_OF_THE_LAST_PLACE[decimals.min(9) as usize];
    let whole = rest as i32;
    written.push_str(&whole.to_string());
    if decimals > 0 {
        written.push('.');
        rest -= whole as f32;
        for _ in 0..decimals {
            rest *= 10.0;
            let digit = rest as i32;
            written.push_str(&digit.to_string());
            rest -= digit as f32;
        }
    }
}
