use super::benchmark01::take_the_other_material;
use super::engine::{Engine, Wait};
use super::label::{Alignment, Font, Label};
use super::legacy_text::{Anchor, LegacyText};

const FRAMES: i32 = 1_000_000;

#[derive(Clone, Debug, Default)]
pub struct Benchmark01Ugui {
    pub benchmark_type: i32,
    pub tm_pro_font: Option<Font>,
    pub text_mesh_font: Option<Font>,
    pub label: Option<Label>,
    pub text: Option<LegacyText>,
    materials: [Option<String>; 2],
    pub index: i32,
}

impl Benchmark01Ugui {
    pub fn start(&mut self, engine: &impl Engine) -> Option<Wait> {
        if self.benchmark_type == 0 {
            let label =
                self.label.insert(Label::with_the_font(self.tm_pro_font.clone().or_else(|| engine.default_font())));
            label.font_size = 48.0;
            label.alignment = Alignment::Center;
            label.extra_padding = true;
            let bevel = engine.material("Fonts & Materials/LiberationSans SDF - BEVEL");
            self.materials = [Some(label.font.as_ref()?.material.clone()), bevel];
        } else if self.benchmark_type == 1 {
            let text = self.text.insert(LegacyText::default());
            text.font.clone_from(&self.text_mesh_font);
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
            label.set_text(&format!("The <#0050FF>count is: </color>{count}"));
            if count == 999 {
                take_the_other_material(label, &self.materials);
            }
        } else if let Some(text) = self.text.as_mut().filter(|_| self.benchmark_type == 1) {
            text.text = format!("The <color=#0050FF>count is: </color>{count}");
        }
        self.index += 1;
        Some(Wait::Frame)
    }
}
