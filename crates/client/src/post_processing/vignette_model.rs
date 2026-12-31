use super::drawing::Texture;
use super::models::PostProcessingModel;

pub type VignetteModel = PostProcessingModel<Vignette>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Classic,
    Masked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    pub mode: Mode,
    pub color: [f32; 4],
    pub center: [f32; 2],
    pub intensity: f32,
    pub smoothness: f32,
    pub roundness: f32,
    pub mask: Option<Texture>,
    pub opacity: f32,
    pub rounded: bool,
}

impl Default for Vignette {
    fn default() -> Self {
        Self {
            mode: Mode::Classic,
            color: [0.0, 0.0, 0.0, 1.0],
            center: [0.5, 0.5],
            intensity: 0.45,
            smoothness: 0.2,
            roundness: 1.0,
            mask: None,
            opacity: 1.0,
            rounded: false,
        }
    }
}
