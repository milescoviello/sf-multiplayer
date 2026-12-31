use super::engine::{Engine, Wait};
use super::label::{Alignment, Font, Label};
use super::legacy_text::{Anchor, LegacyText};

const FRAMES: i32 = 1_000_000;

#[derive(Clone, Debug, Default)]
pub struct Benchmark01 {
    pub benchmark_type: i32,
    pub tm_pro_font: Option<Font>,
    pub text_mesh_font: Option<Font>,
    pub label: Option<Label>,
    pub text_mesh: Option<LegacyText>,
    materials: [Option<String>; 2],
    pub index: i32,
}

impl Benchmark01 {
    pub fn start(&mut self, engine: &impl Engine) -> Option<Wait> {
        if self.benchmark_type == 0 {
            let label =
                self.label.insert(Label::with_the_font(self.tm_pro_font.clone().or_else(|| engine.default_font())));
            label.auto_size_text_container = true;
            label.font_size = 48.0;
            label.alignment = Alignment::Center;
            label.extra_padding = true;
            label.enable_word_wrapping = false;
            let shadow = engine.material("Fonts & Materials/LiberationSans SDF - Drop Shadow");
            self.materials = [Some(label.font.as_ref()?.material.clone()), shadow];
        } else if self.benchmark_type == 1 {
            let text = self.text_mesh.insert(LegacyText::default());
            match self.text_mesh_font.clone() {
                Some(font) => text.take_the_font(font),
                None => text.take_arial(engine)?,
            }
            text.font_size = 48;
            text.anchor = Anchor::MiddleCenter;
        }
        self.index = 0;
        self.go_on()
    }

    pub fn go_on(&mut self) -> Option<Wait> {
        if self.index > FRAMES {
            let is_the_last = self.index == FRAMES + 1;
            self.index = FRAMES + 2;
            return is_the_last.then_some(Wait::Frame);
        }
        let count = self.index % 1000;
        if let Some(label) = self.label.as_mut().filter(|_| self.benchmark_type == 0) {
            label.set_text_with("The <#0050FF>count is: </color>{0}", [count as f32, 0.0, 0.0]);
            if count == 999 {
                take_the_other_material(label, &self.materials);
            }
        } else if let Some(text) = self.text_mesh.as_mut().filter(|_| self.benchmark_type == 1) {
            text.text = format!("The <color=#0050FF>count is: </color>{count}");
        }
        self.index += 1;
        Some(Wait::Frame)
    }
}

pub(super) fn take_the_other_material(label: &mut Label, [first, second]: &[Option<String>; 2]) {
    let other = if label.font_shared_material == *first { second } else { first };
    label.font_shared_material.clone_from(other);
}
