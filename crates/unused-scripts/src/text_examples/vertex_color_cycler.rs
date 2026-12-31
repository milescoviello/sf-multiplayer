use super::engine::{Engine, Wait};
use super::label::{Label, Parts};
use super::letters::corners;
use super::text_info::Color;

#[derive(Clone, Debug, Default)]
pub struct VertexColorCycler {
    current_character: usize,
}

impl VertexColorCycler {
    pub fn start(&mut self, label: &mut Label, engine: &mut impl Engine) -> Option<Wait> {
        self.current_character = 0;
        self.animate_vertex_colors(label, engine)
    }

    pub fn animate_vertex_colors(&mut self, label: &mut Label, engine: &mut impl Engine) -> Option<Wait> {
        let count = label.info.character_count;
        if count == 0 {
            return Some(Wait::Seconds(0.25));
        }
        let letter = *label.info.characters.get(self.current_character)?;
        if letter.is_visible {
            let color = any_color(engine);
            label.info.meshes[letter.material_reference_index].colors32[corners(letter.vertex_index)].fill(color);
            label.update_the_parts(Parts::COLORS32);
        }
        self.current_character = (self.current_character + 1) % count;
        Some(Wait::Seconds(0.05))
    }
}

pub(super) fn any_color(engine: &mut impl Engine) -> Color {
    let mut part = || engine.random().range(0, 255) as u8;
    [part(), part(), part(), 255]
}
