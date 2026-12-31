use super::drawing::{Call, Drawing, Filter, Format, Texture, Value, Wrap};
use super::post_processing_context::PostProcessingContext;

const SHADER: &str = "Grain_Generator";
const LOOKUP_SIZE: i32 = 192;

#[derive(Clone, Copy, Debug, Default)]
pub struct GrainComponent {
    grain_lookup: Option<Texture>,
}

pub fn is_active(context: &PostProcessingContext) -> bool {
    let model = &context.profile.grain;
    let knows_the_format = context.drawing.card.formats.contains(&Format::ArgbHalf);
    model.enabled && model.settings.intensity > 0.0 && knows_the_format && !*context.interrupted
}

fn new_lookup(drawing: &mut Drawing) -> Texture {
    let lookup = drawing.new_target([LOOKUP_SIZE; 2], 0, Format::ArgbHalf);
    drawing.set_filter(lookup, Filter::Bilinear);
    drawing.set_wrap(lookup, Wrap::Repeat);
    drawing.say(Call::SetsAnisotropy(lookup, 0));
    drawing.say(Call::Creates(lookup));
    lookup
}

impl GrainComponent {
    pub fn on_disable(&mut self, drawing: &mut Drawing) {
        drawing.destroy(self.grain_lookup.take());
    }

    pub fn prepare(&mut self, context: &mut PostProcessingContext, material: &'static str, offset: [f32; 2]) {
        const FASTEST: f32 = 20.0;
        let settings = context.profile.grain.settings;
        context.drawing.say(Call::Enables(material, "GRAIN"));
        if !context.drawing.is_created(self.grain_lookup) {
            context.drawing.destroy(self.grain_lookup);
            self.grain_lookup = Some(new_lookup(context.drawing));
        }
        let generator = context.material(SHADER);
        let phase = context.time.realtime_since_startup / FASTEST;
        let size = context
            .size()
            .map(|side| (f64::from(side as f32) / f64::from(LOOKUP_SIZE as f32) / f64::from(settings.size)) as f32);
        let drawing = &mut *context.drawing;
        drawing.set(generator, "_Phase", Value::Float(phase));
        drawing.blit(None, self.grain_lookup, generator, i32::from(settings.colored));
        drawing.set(material, "_GrainTex", Value::Texture(self.grain_lookup));
        drawing.set_vector(material, "_Grain_Params1", [settings.luminance_contribution, settings.intensity * 20.0]);
        drawing.set_vector(material, "_Grain_Params2", [size[0], size[1], offset[0], offset[1]]);
    }
}
