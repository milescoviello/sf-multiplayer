use crate::engine::Engine;
use crate::label::{Label, Layout};
use crate::letters::corners;
use crate::pointer::Pointer;
use crate::vertex_color_cycler::any_color;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub log: Option<String>,
    pub has_failed: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TextSelectorA {
    is_hovering_object: bool,
    selected_link: Option<usize>,
    last_char_index: Option<usize>,
    last_word_index: Option<usize>,
}

impl TextSelectorA {
    pub fn awake(label: &mut Label, layout: &mut impl Layout) -> Self {
        layout.force_mesh_update(label);
        Self::default()
    }

    pub fn is_hovering_object(&self) -> bool {
        self.is_hovering_object
    }

    pub fn late_update(&mut self, label: &mut Label, pointer: &impl Pointer, engine: &mut impl Engine) -> Outcome {
        self.is_hovering_object = pointer.is_over(label);
        if !self.is_hovering_object {
            return Outcome { log: None, has_failed: false };
        }
        self.color_a_letter(label, pointer, engine);
        let log = self.select_a_link(label, pointer);
        Outcome { log, has_failed: !self.color_a_word(label, pointer, engine) }
    }

    fn color_a_letter(&mut self, label: &mut Label, pointer: &impl Pointer, engine: &mut impl Engine) {
        let Some(found) = pointer.visible_character(label) else { return };
        if self.last_char_index != Some(found) && pointer.holds_shift() {
            self.last_char_index = Some(found);
            let letter = label.info.characters[found];
            let own = &mut label.info.meshes[letter.material_reference_index];
            own.colors32[corners(letter.vertex_index)].fill(any_color(engine));
            own.mesh.colors32.clone_from(&own.colors32);
        }
    }

    fn select_a_link(&mut self, label: &Label, pointer: &impl Pointer) -> Option<String> {
        let found = pointer.link(label);
        if found == self.selected_link {
            return None;
        }
        self.selected_link = found;
        let link = &label.info.links[found?];
        Some(format!("Link ID: \"{}\"   Link Text: \"{}\"", link.id, label.info.link_text(link)))
    }

    fn color_a_word(&mut self, label: &mut Label, pointer: &impl Pointer, engine: &mut impl Engine) -> bool {
        let Some(found) = pointer.word(label) else { return true };
        if self.last_word_index != Some(found) {
            self.last_word_index = Some(found);
            let word = label.info.words[found];
            let color = any_color(engine);
            let own = &mut label.info.meshes[0];
            for letter in &label.info.characters[word.first_character_index..][..word.character_count] {
                let Some(colors) = own.colors32.get_mut(corners(letter.vertex_index)) else { return false };
                colors.fill(color);
            }
            own.mesh.colors32.clone_from(&own.colors32);
        }
        true
    }

    pub fn on_pointer_enter(&mut self) -> &'static str {
        self.is_hovering_object = true;
        "OnPointerEnter()"
    }

    pub fn on_pointer_exit(&mut self) -> &'static str {
        self.is_hovering_object = false;
        "OnPointerExit()"
    }
}
