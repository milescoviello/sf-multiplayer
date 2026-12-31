use super::drawing::{Call, Value};
use super::post_processing_context::PostProcessingContext;

pub fn is_active(context: &PostProcessingContext) -> bool {
    let model = &context.profile.user_lut;
    let is_square_when_unfolded = model.settings.lut.is_some_and(|lut| {
        let [width, height] = context.drawing.size(lut);
        height == (width as f32).sqrt() as i32
    });
    model.enabled && is_square_when_unfolded && model.settings.contribution > 0.0 && !*context.interrupted
}

pub fn prepare(context: &mut PostProcessingContext, uber: &'static str) {
    let settings = context.profile.user_lut.settings;
    let Some(lut) = settings.lut else { return };
    let [width, height] = context.drawing.size(lut).map(|side| side as f32);
    context.drawing.say(Call::Enables(uber, "USER_LUT"));
    context.drawing.set(uber, "_UserLut", Value::Texture(Some(lut)));
    let sizes = [1.0 / width, 1.0 / height, height - 1.0, settings.contribution];
    context.drawing.set_vector(uber, "_UserLut_Params", sizes);
}

pub fn on_gui(context: &mut PostProcessingContext) {
    context.show(context.profile.user_lut.settings.lut);
}
