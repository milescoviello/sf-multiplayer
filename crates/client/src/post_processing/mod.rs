pub mod ambient_occlusion_component;
pub mod ambient_occlusion_model;
pub mod antialiasing_model;
pub mod attributes;
pub mod bloom_component;
pub mod builtin_debug_views_component;
pub mod builtin_debug_views_model;
pub mod chromatic_aberration_component;
pub mod color_grading_component;
pub mod color_grading_curve;
pub mod color_grading_model;
pub mod depth_of_field_component;
pub mod depth_of_field_model;
pub mod dithering_component;
pub mod drawing;
pub mod eye_adaptation_component;
pub mod eye_adaptation_model;
pub mod fog_component;
pub mod fxaa_component;
pub mod grain_component;
pub mod graphics_utils;
pub mod models;
pub mod motion_blur_component;
pub mod post_processing_behaviour;
pub mod post_processing_context;
pub mod screen_effects;
pub mod screen_space_reflection_component;
pub mod screen_space_reflection_model;
pub mod shaders;
pub mod slots;
pub mod stored;
pub mod taa_component;
#[cfg(test)]
mod tests;
pub mod user_lut_component;
pub mod vignette_component;
pub mod vignette_model;
#[cfg(test)]
mod words;

pub use post_processing_context::Time;
pub use screen_effects::ScreenEffects;

const BLIT: &str = "Blit";
const DEPTH: i32 = 1;
const DEPTH_NORMALS: i32 = 2;
const MOTION_VECTORS: i32 = 4;

fn approximately(one: f32, other: f32) -> bool {
    const SHARE: f32 = 1e-6;
    const SMALLEST: f32 = 8.0 * f32::from_bits(1);
    (other - one).abs() < (SHARE * one.abs().max(other.abs())).max(SMALLEST)
}
