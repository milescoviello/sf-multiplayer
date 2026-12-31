use super::models::PostProcessingModel;

pub type AntialiasingModel = PostProcessingModel<Antialiasing>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    #[default]
    Fxaa,
    Taa,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FxaaPreset {
    ExtremePerformance,
    Performance,
    #[default]
    Default,
    Quality,
    ExtremeQuality,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taa {
    pub jitter_spread: f32,
    pub sharpen: f32,
    pub stationary_blending: f32,
    pub motion_blending: f32,
}

impl Default for Taa {
    fn default() -> Self {
        Self { jitter_spread: 0.75, sharpen: 0.3, stationary_blending: 0.95, motion_blending: 0.85 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Antialiasing {
    pub method: Method,
    pub fxaa_preset: FxaaPreset,
    pub taa: Taa,
}

impl Default for Antialiasing {
    fn default() -> Self {
        Self { method: Method::Fxaa, fxaa_preset: FxaaPreset::Default, taa: Taa::default() }
    }
}
