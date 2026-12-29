use sf_maps::draw::{ChromaticAberration, Image};

use super::post_processing_behaviour::Uber;
use crate::render::{Gpu, upload};

pub struct ChromaticAberrationComponent {
    intensity: f32,
    pub spectrum: wgpu::Texture,
}

impl ChromaticAberrationComponent {
    pub fn new(gpu: &Gpu, settings: ChromaticAberration, images: &[Image]) -> Self {
        Self { intensity: settings.intensity, spectrum: upload(gpu, &images[settings.spectrum]) }
    }

    pub fn prepare(&self, uber: &mut Uber) {
        uber.chromatic_aberration = self.intensity * 0.03;
    }
}
