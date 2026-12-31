use crate::color::{Tone, WHITE};
use crate::engine::Engine;
use crate::label::Font;

pub const ARIAL: &str = "Fonts/ARIAL";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    UpperLeft,
    MiddleCenter,
    LowerCenter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LegacyText {
    pub text: String,
    pub font: Option<Font>,
    pub material: Option<String>,
    pub font_size: i32,
    pub anchor: Anchor,
    pub color: Tone,
}

impl Default for LegacyText {
    fn default() -> Self {
        Self { text: String::new(), font: None, material: None, font_size: 0, anchor: Anchor::default(), color: WHITE }
    }
}

impl LegacyText {
    pub fn take_the_font(&mut self, font: Font) {
        self.material = Some(font.material.clone());
        self.font = Some(font);
    }

    pub fn take_arial(&mut self, engine: &impl Engine) -> Option<()> {
        self.take_the_font(engine.font(ARIAL)?);
        Some(())
    }
}
