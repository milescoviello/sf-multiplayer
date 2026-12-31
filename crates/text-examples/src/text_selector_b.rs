use sf_physics::math::{Quat, Vec3};

use crate::color::tint;
use crate::label::{Label, Parts};
use crate::letters::{ONE, corners, flat, middle_of};
use crate::matrix::Matrix;
use crate::pointer::Pointer;
use crate::text_info::Color;

const PALE_YELLOW: Color = [255, 255, 192, 255];

#[derive(Clone, Debug, Default)]
pub struct Popup {
    pub is_active: bool,
    pub position: Vec3,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct TextSelectorB {
    pub popup: Option<Popup>,
    listens: bool,
    is_hovering_object: bool,
    selected_word: Option<usize>,
    selected_link: Option<usize>,
    last_index: Option<usize>,
    matrix: Matrix,
}

impl TextSelectorB {
    pub fn awake(popup: Popup) -> Self {
        Self {
            popup: Some(Popup { is_active: false, ..popup }),
            listens: false,
            is_hovering_object: false,
            selected_word: None,
            selected_link: None,
            last_index: None,
            matrix: Matrix::default(),
        }
    }

    pub fn on_enable(&mut self) {
        self.listens = true;
    }

    pub fn on_disable(&mut self) {
        self.listens = false;
    }

    pub fn listens(&self) -> bool {
        self.listens
    }

    pub fn on_text_changed(label: &mut Label, is_its_own: bool) {
        if is_its_own {
            label.info.copy_mesh_info_vertex_data();
        }
    }

    pub fn on_pointer_enter(&mut self) {
        self.is_hovering_object = true;
    }

    pub fn on_pointer_exit(&mut self) {
        self.is_hovering_object = false;
    }

    pub fn late_update(&mut self, label: &mut Label, pointer: &impl Pointer) {
        if !self.is_hovering_object {
            if self.last_index.is_some() {
                restore_cached_vertex_attributes(label, self.last_index.take());
            }
            return;
        }
        self.grow_a_letter(label, pointer);
        self.tint_a_word(label, pointer);
        self.select_a_link(label, pointer);
    }

    fn grow_a_letter(&mut self, label: &mut Label, pointer: &impl Pointer) {
        let found = pointer.visible_character(label);
        if found.is_none() || found != self.last_index {
            restore_cached_vertex_attributes(label, self.last_index.take());
        }
        let Some(index) = found.filter(|_| found != self.last_index && pointer.holds_shift()) else { return };
        self.last_index = found;
        let letter = label.info.characters[index];
        let own = &mut label.info.meshes[letter.material_reference_index];
        let middle = flat(middle_of(&own.vertices, letter.vertex_index));
        self.matrix = Matrix::trs(Vec3::ZERO, Quat::IDENTITY, ONE * 1.5);
        for vertex in &mut own.vertices[corners(letter.vertex_index)] {
            *vertex = self.matrix.multiply_point_3x4(*vertex - middle) + middle;
        }
        own.colors32[corners(letter.vertex_index)].fill(PALE_YELLOW);
        own.swap_vertex_data(letter.vertex_index, own.vertices.len() - 4);
        label.update_the_parts(Parts::ALL);
    }

    fn tint_a_word(&mut self, label: &mut Label, pointer: &impl Pointer) {
        const BACK: f32 = 1.33333;
        const DARKER: f32 = 0.75;
        let found = pointer.word(label);
        if self.popup.is_some()
            && let Some(selected) = self.selected_word
            && found != self.selected_word
        {
            tint_the_word(label, selected, BACK);
            self.selected_word = None;
        }
        if let Some(found) = found
            && self.selected_word != Some(found)
            && !pointer.holds_shift()
        {
            self.selected_word = Some(found);
            tint_the_word(label, found, DARKER);
        }
    }

    fn select_a_link(&mut self, label: &Label, pointer: &impl Pointer) {
        let found = pointer.link(label);
        if found == self.selected_link {
            return;
        }
        self.selected_link = found;
        let Some(popup) = &mut self.popup else { return };
        popup.is_active = false;
        let Some(found) = found else { return };
        let text = match label.info.links[found].id.as_str() {
            "id_01" => "You have selected link <#ffff00> ID 01",
            "id_02" => "You have selected link <#ffff00> ID 02",
            _ => return,
        };
        *popup = Popup { is_active: true, position: pointer.on_the_plane_of(label), text: text.to_owned() };
    }
}

fn tint_the_word(label: &mut Label, word: usize, by: f32) {
    let word = label.info.words[word];
    for letter in &label.info.characters[word.first_character_index..][..word.character_count] {
        let colors = &mut label.info.meshes[letter.material_reference_index].colors32;
        let color = tint(colors[letter.vertex_index], by);
        colors[corners(letter.vertex_index)].fill(color);
    }
    label.update_the_parts(Parts::ALL);
}

fn restore_cached_vertex_attributes(label: &mut Label, index: Option<usize>) {
    let Some(index) = index.filter(|index| *index < label.info.character_count) else { return };
    let letter = label.info.characters[index];
    let before = &label.info.cached[letter.material_reference_index];
    let own = &mut label.info.meshes[letter.material_reference_index];
    let last = (before.vertices.len() / 4 - 1) * 4;
    for corners in [corners(letter.vertex_index), corners(last)] {
        own.vertices[corners.clone()].copy_from_slice(&before.vertices[corners.clone()]);
        own.colors32[corners.clone()].copy_from_slice(&before.colors32[corners.clone()]);
        own.uvs0[corners.clone()].copy_from_slice(&before.uvs0[corners.clone()]);
        own.uvs2[corners.clone()].copy_from_slice(&before.uvs2[corners]);
    }
    label.update_the_parts(Parts::ALL);
}
