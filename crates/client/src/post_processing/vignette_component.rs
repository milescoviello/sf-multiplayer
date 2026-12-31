use super::drawing::{Call, Value};
use super::post_processing_context::PostProcessingContext;
use super::vignette_model::Mode;

pub fn is_active(context: &PostProcessingContext) -> bool {
    context.profile.vignette.enabled && !*context.interrupted
}

pub fn prepare(context: &mut PostProcessingContext, uber: &'static str) {
    let settings = context.profile.vignette.settings;
    let drawing = &mut *context.drawing;
    drawing.set_vector(uber, "_Vignette_Color", settings.color);
    if settings.mode == Mode::Classic {
        let roundness = f64::from(settings.roundness);
        let shape = [
            settings.intensity * 3.0,
            settings.smoothness * 5.0,
            ((1.0 - roundness) * 6.0 + roundness) as f32,
            f32::from(u8::from(settings.rounded)),
        ];
        drawing.set_vector(uber, "_Vignette_Center", settings.center);
        drawing.say(Call::Enables(uber, "VIGNETTE_CLASSIC"));
        drawing.set_vector(uber, "_Vignette_Settings", shape);
    } else if settings.mask.is_some() && settings.opacity > 0.0 {
        drawing.say(Call::Enables(uber, "VIGNETTE_MASKED"));
        drawing.set(uber, "_Vignette_Mask", Value::Texture(settings.mask));
        drawing.set(uber, "_Vignette_Opacity", Value::Float(settings.opacity));
    }
}
