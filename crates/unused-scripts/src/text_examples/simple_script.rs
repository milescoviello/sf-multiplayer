use super::engine::Engine;
use super::label::{Alignment, Label};

#[derive(Clone, Debug, Default)]
pub struct SimpleScript {
    pub label: Label,
    frame: f32,
}

impl SimpleScript {
    pub fn start(&mut self, engine: &impl Engine) {
        self.label = Label {
            auto_size_text_container: true,
            font_size: 48.0,
            alignment: Alignment::Center,
            enable_word_wrapping: false,
            ..engine.new_label()
        };
    }

    pub fn update(&mut self, engine: &impl Engine) {
        self.label.set_text_with("The <#0050FF>count is: </color>{0:2}", [self.frame % 1000.0, 0.0, 0.0]);
        self.frame += engine.delta_time();
    }
}
