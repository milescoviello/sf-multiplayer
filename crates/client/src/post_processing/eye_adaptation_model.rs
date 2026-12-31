use super::models::PostProcessingModel;

pub type EyeAdaptationModel = PostProcessingModel<EyeAdaptation>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EyeAdaptationType {
    #[default]
    Progressive,
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeAdaptation {
    pub low_percent: f32,
    pub high_percent: f32,
    pub min_luminance: f32,
    pub max_luminance: f32,
    pub key_value: f32,
    pub dynamic_key_value: bool,
    pub adaptation_type: EyeAdaptationType,
    pub speed_up: f32,
    pub speed_down: f32,
    pub log_min: i32,
    pub log_max: i32,
}

impl Default for EyeAdaptation {
    fn default() -> Self {
        Self {
            low_percent: 45.0,
            high_percent: 95.0,
            min_luminance: -5.0,
            max_luminance: 1.0,
            key_value: 0.25,
            dynamic_key_value: true,
            adaptation_type: EyeAdaptationType::Progressive,
            speed_up: 2.0,
            speed_down: 1.0,
            log_min: -8,
            log_max: 4,
        }
    }
}
