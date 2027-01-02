use super::drawing::{Call, Surface, Texture, Value};
use super::post_processing_context::PostProcessingContext;

const TEXTURE_COUNT: usize = 64;

#[derive(Clone, Debug, Default)]
pub struct DitheringComponent {
    noise_textures: Vec<Texture>,
    texture_index: usize,
}

pub fn is_active(context: &PostProcessingContext) -> bool {
    context.profile.dithering.enabled && !*context.interrupted
}

impl DitheringComponent {
    pub fn on_disable(&mut self) {
        self.noise_textures.clear();
    }

    pub fn start_again(&mut self) {
        self.texture_index = 0;
    }

    fn load_noise_textures(&mut self, context: &mut PostProcessingContext) {
        const SIZE: [i32; 2] = [64, 64];
        let load = |index: usize| {
            let texture = context.drawing.enter(Surface { size: SIZE, is_there: true, ..Surface::default() });
            context.drawing.say(Call::LoadsNoise(texture, index));
            texture
        };
        self.noise_textures = (0..TEXTURE_COUNT).map(load).collect();
    }

    pub fn count_a_picture(&mut self) {
        self.texture_index = (self.texture_index + 1) % TEXTURE_COUNT;
    }

    pub fn prepare(&mut self, context: &mut PostProcessingContext, material: &'static str, offset: [f32; 2]) {
        self.count_a_picture();
        if self.noise_textures.is_empty() {
            self.load_noise_textures(context);
        }
        let noise = self.noise_textures[self.texture_index];
        let [across, up] = context.drawing.size(noise);
        let [width, height] = context.size();
        let place = [width as f32 / across as f32, height as f32 / up as f32, offset[0], offset[1]];
        context.drawing.say(Call::Enables(material, "DITHERING"));
        context.drawing.set(material, "_DitheringTex", Value::Texture(Some(noise)));
        context.drawing.set_vector(material, "_DitheringCoords", place);
    }
}
