use super::models::PostProcessingModel;

pub type ScreenSpaceReflectionModel = PostProcessingModel<ScreenSpaceReflection>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SSRResolution {
    High = 0,
    #[default]
    Low = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SSRReflectionBlendType {
    #[default]
    PhysicallyBased,
    Additive,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntensitySettings {
    pub reflection_multiplier: f32,
    pub fade_distance: f32,
    pub fresnel_fade: f32,
    pub fresnel_fade_power: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReflectionSettings {
    pub blend_type: SSRReflectionBlendType,
    pub reflection_quality: SSRResolution,
    pub max_distance: f32,
    pub iteration_count: i32,
    pub step_size: i32,
    pub width_modifier: f32,
    pub reflection_blur: f32,
    pub reflect_backfaces: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenEdgeMask {
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSpaceReflection {
    pub reflection: ReflectionSettings,
    pub intensity: IntensitySettings,
    pub screen_edge_mask: ScreenEdgeMask,
}

impl Default for ScreenSpaceReflection {
    fn default() -> Self {
        Self {
            reflection: ReflectionSettings {
                blend_type: SSRReflectionBlendType::PhysicallyBased,
                reflection_quality: SSRResolution::Low,
                max_distance: 100.0,
                iteration_count: 256,
                step_size: 3,
                width_modifier: 0.5,
                reflection_blur: 1.0,
                reflect_backfaces: false,
            },
            intensity: IntensitySettings {
                reflection_multiplier: 1.0,
                fade_distance: 100.0,
                fresnel_fade: 1.0,
                fresnel_fade_power: 1.0,
            },
            screen_edge_mask: ScreenEdgeMask { intensity: 0.03 },
        }
    }
}
