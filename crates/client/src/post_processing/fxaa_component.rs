use bytemuck::{Pod, Zeroable};

use super::dithering_component::Dithering;
use super::graphics_utils::{GraphicsUtils, Pass};
use crate::render::Gpu;

const SHADER: &str = include_str!("../shaders/post_processing/fxaa.wgsl");
const QUALITY_PRESETS: [[f32; 3]; 5] =
    [[0.0, 0.333, 0.0833], [0.25, 0.25, 0.0833], [0.75, 0.166, 0.0833], [1.0, 0.125, 0.0625], [1.0, 0.063, 0.0312]];

pub struct FxaaComponent {
    quality: [f32; 3],
    fxaa: Pass,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    dithering: [f32; 4],
    quality: [f32; 3],
    has_dithering: u32,
    zero: u32,
    padding: [u32; 3],
}

impl FxaaComponent {
    pub fn new(gpu: &Gpu, utils: &mut GraphicsUtils, preset: usize, output: wgpu::TextureFormat) -> Self {
        Self { quality: QUALITY_PRESETS[preset], fxaa: utils.material(gpu, SHADER, &[("fxaa", output)])[0] }
    }

    pub fn render(
        &self,
        gpu: &Gpu,
        utils: &GraphicsUtils,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        dithering: Option<&Dithering>,
        destination: &wgpu::TextureView,
    ) {
        let uniforms = Uniforms {
            dithering: dithering.map_or([0.0; 4], |dithering| dithering.coordinates),
            quality: self.quality,
            has_dithering: u32::from(dithering.is_some()),
            zero: 0,
            padding: [0; 3],
        };
        let noise = dithering.map_or(source, |dithering| dithering.texture);
        utils.blit(gpu, encoder, self.fxaa, &uniforms, &[source, source, source, noise], destination);
    }
}
