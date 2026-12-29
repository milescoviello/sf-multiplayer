use sf_maps::draw::{ChromaticAberration, Image};

use super::post_processing_behaviour::Uber;
use crate::render::{Gpu, Target, upload};

pub struct ChromaticAberrationComponent {
    intensity: f32,
    pub spectrum: Target,
}

impl ChromaticAberrationComponent {
    pub fn new(gpu: &Gpu, settings: ChromaticAberration, images: &[Image]) -> Self {
        const RED_GREEN_BLUE: [u8; 12] = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255];
        let spectrum = match settings.spectrum {
            Some(spectrum) => upload(gpu, &images[spectrum]),
            None => gpu.texture([3, 1], wgpu::TextureFormat::Rgba8Unorm, &RED_GREEN_BLUE),
        };
        Self { intensity: settings.intensity, spectrum: spectrum.into() }
    }

    pub fn prepare(&self, uber: &mut Uber) {
        uber.chromatic_aberration = self.intensity * 0.03;
    }
}
