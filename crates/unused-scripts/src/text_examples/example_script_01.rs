use super::engine::Engine;
use super::label::{Label, Layout};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(non_camel_case_types, reason = "spelled as in TMP_ExampleScript_01")]
pub enum objectType {
    #[default]
    TextMeshPro,
    TextMeshProUgui,
}

#[derive(Clone, Debug, Default)]
pub struct ExampleScript01 {
    pub is_static: bool,
    pub label: Label,
    pub count: i32,
}

impl ExampleScript01 {
    pub fn awake(is_static: bool, there: Option<Label>, layout: &mut impl Layout, engine: &impl Engine) -> Self {
        let mut label = there.unwrap_or_else(|| engine.new_label());
        if let Some(font) = engine.font("Fonts & Materials/Anton SDF") {
            label.set_font(font);
        }
        label.font_shared_material = engine.material("Fonts & Materials/Anton SDF - Drop Shadow");
        label.font_size = 120.0;
        label.set_text("A <#0080ff>simple</color> line of text.");
        label.size_delta = layout.preferred_size(&label);
        Self { is_static, label, count: 0 }
    }

    pub fn update(&mut self) {
        if !self.is_static {
            let count = (self.count % 1000) as f32;
            self.label.set_text_with("The count is <#0080ff>{0}</color>", [count, 0.0, 0.0]);
            self.count = self.count.wrapping_add(1);
        }
    }
}
