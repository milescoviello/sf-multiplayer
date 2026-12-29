use bytemuck::{Pod, Zeroable};
use sf_maps::UnityRandom;
use sf_maps::draw::{Image, PostProcessingProfile, Vignette};

use super::bloom_component::{BloomComponent, texel_of};
use super::chromatic_aberration_component::ChromaticAberrationComponent;
use super::color_grading_component::ColorGradingComponent;
use super::dithering_component::DitheringComponent;
use super::fxaa_component::FxaaComponent;
use super::graphics_utils::{GraphicsUtils, Pass};
use super::render_texture_factory::RenderTextureFactory;
use super::vignette_component;
use crate::render::{Gpu, SCENE_FORMAT, Target};

const UBER_SHADER: &str = include_str!("../shaders/post_processing/uber.wgsl");
const DEFAULT_FXAA_PRESET: usize = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Uber {
    pub vignette_color: [f32; 4],
    pub vignette: [f32; 4],
    pub log_lut: [f32; 4],
    pub dithering: [f32; 4],
    pub vignette_center: [f32; 2],
    pub bloom_texel: [f32; 2],
    pub bloom: [f32; 2],
    pub main_size: [f32; 2],
    pub chromatic_aberration: f32,
    pub has_vignette: u32,
    pub has_dithering: u32,
    padding: u32,
}

pub struct PostProcessingBehaviour {
    utils: GraphicsUtils,
    bloom: BloomComponent,
    chromatic_aberration: Option<ChromaticAberrationComponent>,
    color_grading: ColorGradingComponent,
    vignette: Option<Vignette>,
    dithering: Option<DitheringComponent>,
    fxaa: FxaaComponent,
    factory: RenderTextureFactory,
    size: [u32; 2],
    has_antialiasing: bool,
    uber: Pass,
    uber_to_antialias: Pass,
    copy: Pass,
    turn_over: Pass,
}

impl PostProcessingBehaviour {
    pub fn new(
        gpu: &Gpu,
        output: wgpu::TextureFormat,
        profile: PostProcessingProfile,
        noise: &[Image],
        images: &[Image],
    ) -> Self {
        let mut utils = GraphicsUtils::new(gpu);
        let uber = utils.material(gpu, UBER_SHADER, &[("uber", output), ("uber", SCENE_FORMAT)]);
        let turned = [("copy", SCENE_FORMAT), ("turn_over", output)];
        let blits = utils.material(gpu, "", &turned);
        let preset = profile.antialiasing.unwrap_or(DEFAULT_FXAA_PRESET);
        Self {
            bloom: BloomComponent::new(gpu, &mut utils, profile.bloom),
            chromatic_aberration: profile
                .chromatic_aberration
                .map(|settings| ChromaticAberrationComponent::new(gpu, settings, images)),
            color_grading: ColorGradingComponent::new(gpu, &mut utils, profile.color_grading),
            vignette: profile.vignette,
            dithering: profile.dithering.then(|| DitheringComponent::new(gpu, noise)),
            factory: RenderTextureFactory::default(),
            size: [0; 2],
            fxaa: FxaaComponent::new(gpu, &mut utils, preset, output),
            has_antialiasing: profile.antialiasing.is_some(),
            uber: uber[0],
            uber_to_antialias: uber[1],
            copy: blits[0],
            turn_over: blits[1],
            utils,
        }
    }

    pub fn enable_antialiasing(&mut self, is_enabled: bool) {
        self.has_antialiasing = is_enabled;
    }

    pub fn start_noise_again(&mut self) {
        self.dithering.iter_mut().for_each(DitheringComponent::start_again);
    }

    pub fn copy(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, source: &Target, destination: &Target) {
        self.utils.blit(gpu, encoder, self.copy, &0_u128, &[source], &destination.view);
    }

    pub fn turn_over(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        source: &Target,
        destination: &wgpu::TextureView,
    ) {
        self.utils.blit(gpu, encoder, self.turn_over, &0_u128, &[source], destination);
    }

    pub fn on_render_image(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        source: &Target,
        destination: &Target,
        random: &mut UnityRandom,
    ) {
        let size = source.size();
        if std::mem::replace(&mut self.size, size) != size {
            self.factory.forget_all();
            self.utils.forget_all();
        }
        let mut uber = Uber { main_size: size.map(|side| side as f32), ..Uber::zeroed() };
        let glow = self.bloom.prepare(gpu, &mut self.utils, &mut self.factory, encoder, source);
        uber.bloom = [glow.sample_scale, glow.intensity];
        uber.bloom_texel = texel_of(&glow.texture);
        self.chromatic_aberration.iter().for_each(|component| component.prepare(&mut uber));
        self.color_grading.prepare(&mut uber);
        self.vignette.iter().for_each(|settings| vignette_component::prepare(settings, &mut uber));
        let dithering = self.dithering.as_mut().map(|component| component.prepare(size, random));
        let spectrum = self.chromatic_aberration.as_ref().map_or(source, |component| &component.spectrum);
        let lut = &self.color_grading.baked_lut;
        if self.has_antialiasing {
            let graded = self.factory.get(gpu, size);
            let textures = [source, &glow.texture, lut, source, spectrum];
            self.utils.blit(gpu, encoder, self.uber_to_antialias, &uber, &textures, &graded.view);
            self.fxaa.render(gpu, &mut self.utils, encoder, &graded, dithering.as_ref(), &destination.view);
        } else {
            let noise = dithering.as_ref().map_or(source, |dithering| dithering.texture);
            if let Some(dithering) = &dithering {
                (uber.has_dithering, uber.dithering) = (1, dithering.coordinates);
            }
            let textures = [source, &glow.texture, lut, noise, spectrum];
            self.utils.blit(gpu, encoder, self.uber, &uber, &textures, &destination.view);
        }
        self.factory.release_all();
    }
}
