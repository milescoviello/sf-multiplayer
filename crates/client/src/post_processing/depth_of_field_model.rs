use super::models::PostProcessingModel;

pub type DepthOfFieldModel = PostProcessingModel<DepthOfField>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KernelSize {
    Small,
    #[default]
    Medium,
    Large,
    VeryLarge,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthOfField {
    pub focus_distance: f32,
    pub aperture: f32,
    pub focal_length: f32,
    pub use_camera_fov: bool,
    pub kernel_size: KernelSize,
}

impl Default for DepthOfField {
    fn default() -> Self {
        Self {
            focus_distance: 10.0,
            aperture: 5.6,
            focal_length: 50.0,
            use_camera_fov: false,
            kernel_size: KernelSize::Medium,
        }
    }
}
