use sf_physics::script::product;

use crate::text_info::Color;

pub type Tone = [f32; 4];

pub const WHITE: Tone = [1.0; 4];
pub const YELLOW: Color = [255, 255, 0, 255];

pub fn tone_of(color: Color) -> Tone {
    color.map(|part| f32::from(part) / 255.0)
}

pub fn color_of(tone: Tone) -> Color {
    tone.map(|part| product([part.clamp(0.0, 1.0), 255.0]) as u8)
}

pub fn tint(color: Color, by: f32) -> Color {
    color.map(|part| ((f64::from(part) / 255.0 * f64::from(by) * 255.0) as f32).clamp(0.0, 255.0) as u8)
}
