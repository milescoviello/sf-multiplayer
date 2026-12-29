use sf_maps::UnityRandom;
use sf_maps::draw::Image;

use crate::render::{Gpu, Target};

pub struct DitheringComponent {
    noise_textures: Vec<Target>,
    texture_index: usize,
}

pub struct Dithering<'a> {
    pub texture: &'a Target,
    pub coordinates: [f32; 4],
}

impl DitheringComponent {
    pub fn new(gpu: &Gpu, noise: &[Image]) -> Self {
        assert!(!noise.is_empty(), "dither textures are required");
        let texture =
            |image: &Image| gpu.texture([image.width, image.height], wgpu::TextureFormat::R8Unorm, &image.levels[0]);
        Self { noise_textures: noise.iter().map(|image| texture(image).into()).collect(), texture_index: 0 }
    }

    pub fn start_again(&mut self) {
        self.texture_index = 0;
    }

    pub fn prepare(&mut self, [width, height]: [u32; 2], random: &mut UnityRandom) -> Dithering<'_> {
        self.texture_index += 1;
        if self.texture_index >= self.noise_textures.len() {
            self.texture_index = 0;
        }
        let offset = [random.value(), random.value()];
        let texture = &self.noise_textures[self.texture_index];
        let [noise_width, noise_height] = texture.size();
        let scale = [width as f32 / noise_width as f32, height as f32 / noise_height as f32];
        Dithering { texture, coordinates: [scale[0], scale[1], offset[0], offset[1]] }
    }
}
