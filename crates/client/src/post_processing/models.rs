use super::ambient_occlusion_model::AmbientOcclusionModel;
use super::antialiasing_model::AntialiasingModel;
use super::builtin_debug_views_model::BuiltinDebugViewsModel;
use super::color_grading_model::ColorGradingModel;
use super::depth_of_field_model::DepthOfFieldModel;
use super::drawing::{Natives, Texture};
use super::eye_adaptation_model::EyeAdaptationModel;
use super::screen_space_reflection_model::ScreenSpaceReflectionModel;
use super::vignette_model::VignetteModel;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PostProcessingModel<Settings> {
    pub enabled: bool,
    pub settings: Settings,
}

impl<Settings: Default> PostProcessingModel<Settings> {
    pub fn reset(&mut self) {
        self.settings = Settings::default();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bloom {
    pub intensity: f32,
    pub threshold: f32,
    pub soft_knee: f32,
    pub radius: f32,
    pub anti_flicker: bool,
    pub lens_dirt: Option<Texture>,
    pub lens_dirt_intensity: f32,
}

impl Default for Bloom {
    fn default() -> Self {
        Self {
            intensity: 0.5,
            threshold: 1.1,
            soft_knee: 0.5,
            radius: 4.0,
            anti_flicker: false,
            lens_dirt: None,
            lens_dirt_intensity: 3.0,
        }
    }
}

impl Bloom {
    pub fn threshold_linear(&self, natives: Natives) -> f32 {
        (natives.gamma_to_linear)(self.threshold)
    }

    pub fn set_threshold_linear(&mut self, natives: Natives, threshold: f32) {
        self.threshold = (natives.linear_to_gamma)(threshold);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChromaticAberration {
    pub spectral_texture: Option<Texture>,
    pub intensity: f32,
}

impl Default for ChromaticAberration {
    fn default() -> Self {
        Self { spectral_texture: None, intensity: 0.1 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dithering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fog {
    pub exclude_skybox: bool,
}

impl Default for Fog {
    fn default() -> Self {
        Self { exclude_skybox: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub colored: bool,
    pub intensity: f32,
    pub size: f32,
    pub luminance_contribution: f32,
}

impl Default for Grain {
    fn default() -> Self {
        Self { colored: true, intensity: 0.5, size: 1.0, luminance_contribution: 0.8 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionBlur {
    pub shutter_angle: f32,
    pub sample_count: i32,
    pub frame_blending: f32,
}

impl Default for MotionBlur {
    fn default() -> Self {
        Self { shutter_angle: 270.0, sample_count: 10, frame_blending: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserLut {
    pub lut: Option<Texture>,
    pub contribution: f32,
}

impl Default for UserLut {
    fn default() -> Self {
        Self { lut: None, contribution: 1.0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PostProcessingProfile {
    pub instance: i32,
    pub debug_views: BuiltinDebugViewsModel,
    pub fog: PostProcessingModel<Fog>,
    pub antialiasing: AntialiasingModel,
    pub ambient_occlusion: AmbientOcclusionModel,
    pub screen_space_reflection: ScreenSpaceReflectionModel,
    pub depth_of_field: DepthOfFieldModel,
    pub motion_blur: PostProcessingModel<MotionBlur>,
    pub eye_adaptation: EyeAdaptationModel,
    pub bloom: PostProcessingModel<Bloom>,
    pub color_grading: ColorGradingModel,
    pub user_lut: PostProcessingModel<UserLut>,
    pub chromatic_aberration: PostProcessingModel<ChromaticAberration>,
    pub grain: PostProcessingModel<Grain>,
    pub vignette: VignetteModel,
    pub dithering: PostProcessingModel<Dithering>,
}
