use super::models::PostProcessingModel;

pub type BuiltinDebugViewsModel = PostProcessingModel<BuiltinDebugViews>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    None,
    Depth,
    Normals,
    MotionVectors,
    AmbientOcclusion,
    EyeAdaptation,
    FocusPlane,
    PreGradingLog,
    LogLut,
    UserLut,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuiltinDebugViews {
    pub mode: Mode,
    pub depth_scale: f32,
    pub source_opacity: f32,
    pub motion_image_opacity: f32,
    pub motion_image_amplitude: f32,
    pub motion_vectors_opacity: f32,
    pub motion_vectors_resolution: i32,
    pub motion_vectors_amplitude: f32,
}

impl Default for BuiltinDebugViews {
    fn default() -> Self {
        Self {
            mode: Mode::None,
            depth_scale: 1.0,
            source_opacity: 1.0,
            motion_image_opacity: 0.0,
            motion_image_amplitude: 16.0,
            motion_vectors_opacity: 1.0,
            motion_vectors_resolution: 24,
            motion_vectors_amplitude: 64.0,
        }
    }
}

impl BuiltinDebugViewsModel {
    pub fn is_mode_active(&self, mode: Mode) -> bool {
        self.settings.mode == mode
    }

    pub fn will_interrupt(&self) -> bool {
        let goes_on = [Mode::None, Mode::EyeAdaptation, Mode::PreGradingLog, Mode::LogLut, Mode::UserLut];
        !goes_on.into_iter().any(|mode| self.is_mode_active(mode))
    }
}
