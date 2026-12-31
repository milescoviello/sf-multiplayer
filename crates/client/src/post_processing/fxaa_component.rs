use super::antialiasing_model::Method;
use super::drawing::Texture;
use super::post_processing_context::PostProcessingContext;

pub const SHADER: &str = "FXAA";
const QUALITY_PRESETS: [[f32; 3]; 5] =
    [[0.0, 0.333, 0.0833], [0.25, 0.25, 0.0833], [0.75, 0.166, 0.0833], [1.0, 0.125, 0.0625], [1.0, 0.063, 0.0312]];
const CONSOLE_PRESETS: [[f32; 4]; 5] = [
    [0.33, 8.0, 0.25, 0.06],
    [0.33, 8.0, 0.125, 0.06],
    [0.5, 8.0, 0.125, 0.05],
    [0.5, 4.0, 0.125, 0.04],
    [0.5, 2.0, 0.125, 0.04],
];

pub fn is_active(context: &PostProcessingContext) -> bool {
    let model = &context.profile.antialiasing;
    model.enabled && model.settings.method == Method::Fxaa && !*context.interrupted
}

pub fn render(context: &mut PostProcessingContext, source: Texture, destination: Option<Texture>) {
    let preset = context.profile.antialiasing.settings.fxaa_preset as usize;
    let material = context.material(SHADER);
    context.drawing.set_vector(material, "_QualitySettings", QUALITY_PRESETS[preset]);
    context.drawing.set_vector(material, "_ConsoleSettings", CONSOLE_PRESETS[preset]);
    context.drawing.blit(Some(source), destination, material, 0);
}
