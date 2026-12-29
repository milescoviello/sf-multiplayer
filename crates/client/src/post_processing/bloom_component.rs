use bytemuck::{Pod, Zeroable};
use sf_maps::draw::Bloom;

use super::graphics_utils::{GraphicsUtils, Pass};
use super::render_texture_factory::RenderTextureFactory;
use crate::render::{Gpu, Recording, SCENE_FORMAT, Target};

const SHADER: &str = include_str!("../shaders/post_processing/bloom.wgsl");
const MOST_LEVELS: i32 = 16;

pub struct BloomComponent {
    settings: Bloom,
    prefilter: Pass,
    downsample: Pass,
    upsample: Pass,
}

pub struct Glow {
    pub texture: Target,
    pub sample_scale: f32,
    pub intensity: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    curve: [f32; 3],
    threshold: f32,
    main_texel: [f32; 2],
    prefilter_offset: f32,
    sample_scale: f32,
}

fn threshold_linear(threshold: f32) -> f32 {
    match threshold {
        ..=0.040_45 => threshold / 12.92,
        ..1.0 => ((threshold + 0.055) / 1.055).powf(2.4),
        _ => threshold.powf(2.2),
    }
}

pub fn texel_of(target: &Target) -> [f32; 2] {
    target.size().map(|side| 1.0 / side as f32)
}

impl BloomComponent {
    pub fn new(gpu: &Gpu, utils: &mut GraphicsUtils, settings: Bloom) -> Self {
        let entries = ["prefilter", "downsample", "upsample"].map(|entry| (entry, SCENE_FORMAT));
        let passes = utils.material(gpu, SHADER, &entries);
        Self { settings, prefilter: passes[0], downsample: passes[1], upsample: passes[2] }
    }

    pub fn prepare(
        &self,
        gpu: &Gpu,
        utils: &mut GraphicsUtils,
        factory: &mut RenderTextureFactory,
        recording: &mut Recording,
        source: &Target,
    ) -> Glow {
        let [width, height] = source.size().map(|side| side / 2);
        let depth = (f64::from(height as f32).ln() / 2_f64.ln()) as f32 + self.settings.radius - 8.0;
        let whole_depth = depth as i32;
        let levels = whole_depth.clamp(1, MOST_LEVELS) as usize;
        let threshold = threshold_linear(self.settings.threshold);
        let knee = threshold * self.settings.soft_knee + 1e-5;
        let sample_scale = 0.5 + depth - whole_depth as f32;
        let uniforms = |main: &Target| Uniforms {
            curve: [threshold - knee, knee * 2.0, 0.25 / knee],
            threshold,
            main_texel: texel_of(main),
            prefilter_offset: 0.0,
            sample_scale,
        };
        let mut blit = |pass, textures: &[&Target], size: [u32; 2]| {
            let target = factory.get(gpu, size.map(|side| side.max(1)));
            utils.blit(gpu, recording, pass, &uniforms(textures[0]), textures, &target.view);
            target
        };
        let mut last = blit(self.prefilter, &[source], [width, height]);
        let mut smaller: Vec<Target> = Vec::with_capacity(levels);
        for _ in 0..levels {
            let main = smaller.last().unwrap_or(&last);
            let next = blit(self.downsample, &[main], main.size().map(|side| side / 2));
            smaller.push(next);
        }
        last = smaller.pop().unwrap_or(last);
        for base in smaller.iter().rev() {
            last = blit(self.upsample, &[&last, base], base.size());
        }
        Glow { texture: last, sample_scale, intensity: self.settings.intensity }
    }
}
