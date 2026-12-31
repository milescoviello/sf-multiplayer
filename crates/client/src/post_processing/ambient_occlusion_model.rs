use super::models::PostProcessingModel;

pub type AmbientOcclusionModel = PostProcessingModel<AmbientOcclusion>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SampleCount {
    Lowest = 3,
    Low = 6,
    #[default]
    Medium = 10,
    High = 16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbientOcclusion {
    pub intensity: f32,
    pub radius: f32,
    pub sample_count: SampleCount,
    pub downsampling: bool,
    pub force_forward_compatibility: bool,
    pub ambient_only: bool,
    pub high_precision: bool,
}

impl Default for AmbientOcclusion {
    fn default() -> Self {
        Self {
            intensity: 1.0,
            radius: 0.3,
            sample_count: SampleCount::Medium,
            downsampling: true,
            force_forward_compatibility: false,
            ambient_only: false,
            high_precision: false,
        }
    }
}
