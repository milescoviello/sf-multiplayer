use super::drawing::{Call, Drawing, Filter, PictureFormat, Texture, Value, Wrap};
use super::post_processing_context::PostProcessingContext;

#[derive(Clone, Copy, Debug, Default)]
pub struct ChromaticAberrationComponent {
    spectrum_lut: Option<Texture>,
}

pub fn is_active(context: &PostProcessingContext) -> bool {
    let model = &context.profile.chromatic_aberration;
    model.enabled && model.settings.intensity > 0.0 && !*context.interrupted
}

fn paint_the_spectrum(drawing: &mut Drawing) -> Texture {
    const RED_GREEN_BLUE: [[f32; 4]; 3] = [[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]];
    let spectrum = drawing.new_picture([3, 1], PictureFormat::Rgb24);
    drawing.set_filter(spectrum, Filter::Bilinear);
    drawing.set_wrap(spectrum, Wrap::Clamp);
    drawing.say(Call::SetsAnisotropy(spectrum, 0));
    drawing.say(Call::Paints(spectrum, [3, 1], RED_GREEN_BLUE.to_vec()));
    drawing.say(Call::Applies(spectrum, true));
    spectrum
}

impl ChromaticAberrationComponent {
    pub fn on_disable(&mut self, drawing: &mut Drawing) {
        drawing.destroy(self.spectrum_lut.take());
    }

    pub fn prepare(&mut self, context: &mut PostProcessingContext, uber: &'static str) {
        let settings = context.profile.chromatic_aberration.settings;
        let drawing = &mut *context.drawing;
        let spectrum = settings
            .spectral_texture
            .or_else(|| Some(*self.spectrum_lut.get_or_insert_with(|| paint_the_spectrum(drawing))));
        drawing.say(Call::Enables(uber, "CHROMATIC_ABERRATION"));
        drawing.set(uber, "_ChromaticAberration_Amount", Value::Float(settings.intensity * 0.03));
        drawing.set(uber, "_ChromaticAberration_Spectrum", Value::Texture(spectrum));
    }
}
