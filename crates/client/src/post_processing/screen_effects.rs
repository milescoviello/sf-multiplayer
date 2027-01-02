use std::collections::{HashMap, HashSet};

use bytemuck::{Pod, Zeroable};
use sf_maps::draw::{Image, PostProcessingProfile as Stored};

use super::drawing::{Call, Camera, Card, Drawing, FogMode, Format, Natives, PictureFormat, RenderSettings};
use super::drawing::{Surface, Texture, Value, Wrap};
use super::graphics_utils::GraphicsUtils;
use super::models::PostProcessingProfile;
use super::post_processing_behaviour::{PostProcessingBehaviour, UBER_SHADER};
use super::shaders::{Pass, Shaders};
use super::{Time, stored};
use crate::render::{Gpu, Recording, SCENE_FORMAT, Target, upload};

const BLOOM: &str = include_str!("../shaders/post_processing/bloom.wgsl");
const DEPTH_OF_FIELD: &str = include_str!("../shaders/post_processing/depth_of_field.wgsl");
const FXAA: &str = include_str!("../shaders/post_processing/fxaa.wgsl");
const LUT_GENERATOR: &str = include_str!("../shaders/post_processing/lut_generator.wgsl");
const UBER: &str = include_str!("../shaders/post_processing/uber.wgsl");

struct Passes {
    prefilter: Pass,
    downsample: Pass,
    upsample: Pass,
    generate: Pass,
    uber: Pass,
    uber_to_antialias: Pass,
    fxaa: Pass,
    turn_over: Pass,
    depth_of_field: [Pass; 4],
}

pub struct ScreenEffects {
    behaviour: PostProcessingBehaviour,
    profiles: Vec<PostProcessingProfile>,
    shown_profile: usize,
    drawing: Drawing,
    utils: GraphicsUtils,
    shaders: Shaders,
    passes: Passes,
    values: HashMap<(&'static str, &'static str), Value>,
    keywords: HashSet<(&'static str, &'static str)>,
    pictures: HashMap<Texture, Target>,
    whole_bytes: HashSet<Texture>,
    noise: Vec<Target>,
    source: Texture,
    destination: Texture,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BloomSettings {
    curve: [f32; 3],
    threshold: f32,
    main_texel: [f32; 2],
    prefilter_offset: f32,
    sample_scale: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LutSettings {
    balance: [f32; 4],
    lift: [f32; 4],
    inverse_gamma: [f32; 4],
    gain: [f32; 4],
    offset: [f32; 4],
    power: [f32; 4],
    slope_and_hue_shift: [f32; 4],
    channel_mixer: [[f32; 4]; 3],
    neutral_1: [f32; 4],
    neutral_2: [f32; 4],
    lut: [f32; 4],
    saturation: f32,
    contrast: f32,
    padding: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FxaaSettings {
    dithering: [f32; 4],
    quality: [f32; 3],
    has_dithering: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UberSettings {
    vignette_color: [f32; 4],
    vignette: [f32; 4],
    log_lut: [f32; 4],
    dithering: [f32; 4],
    vignette_center: [f32; 2],
    bloom_texel: [f32; 2],
    bloom: [f32; 2],
    main_size: [f32; 2],
    chromatic_aberration: f32,
    largest_circle: f32,
    edge_of_a_circle: f32,
    has_vignette: u32,
    has_dithering: u32,
    padding: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DepthOfFieldSettings {
    main_texel: [f32; 2],
    distance: f32,
    lens: f32,
    largest_circle: f32,
    circles: f32,
    squeezed: f32,
    padding: u32,
}

fn gamma_to_linear(value: f32) -> f32 {
    match value {
        ..=0.040_45 => value / 12.92,
        ..1.0 => ((value + 0.055) / 1.055).powf(2.4),
        _ => value.powf(2.2),
    }
}

fn linear_to_gamma(value: f32) -> f32 {
    match value {
        ..=0.0 => 0.0,
        ..=0.003_130_8 => value * 12.92,
        ..1.0 => 1.055 * value.powf(0.416_666_7) - 0.055,
        _ => value.powf(0.454_545_45),
    }
}

fn half(value: f32) -> u16 {
    let bits = value.clamp(0.0, 65504.0).to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 112;
    let fraction = (bits & 0x007f_ffff) | 0x0080_0000;
    let shift = if exponent > 0 { 13 } else { 14 - exponent };
    if shift > 24 {
        return 0;
    }
    let base = if exponent > 0 { ((exponent as u32) << 10) - 0x400 } else { 0 };
    (base + ((fraction + (1 << (shift - 1))) >> shift)) as u16
}

fn first<const N: usize>(vector: [f32; 4]) -> [f32; N] {
    std::array::from_fn(|index| vector[index])
}

fn new_drawing() -> Drawing {
    let natives = Natives {
        evaluate_curve: sf_maps::evaluate,
        gamma_to_linear,
        linear_to_gamma,
        inverse: |matrix| glam::Mat4::from_cols_array(&matrix).inverse().to_cols_array(),
        orthographic: |[left, right, bottom, top, near, far]| {
            glam::camera::rh::proj::opengl::orthographic(left, right, bottom, top, near, far).to_cols_array()
        },
    };
    let formats = [Format::ArgbHalf, Format::R8].into();
    let card = Card { formats, is_linear: true, render_targets: 8, shader_level: 50, ..Card::default() };
    let settings = RenderSettings {
        fog: false,
        fog_mode: FogMode::ExponentialSquared,
        fog_density: 0.01,
        fog_start: 0.0,
        fog_end: 300.0,
        fog_color: [0.5, 0.5, 0.5, 1.0],
    };
    Drawing::new(natives, card, Camera { is_hdr: true, ..Camera::default() }, settings, [0; 2])
}

impl ScreenEffects {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat, profiles: &[Stored], noise: &[Image], images: &[Image]) -> Self {
        Self::with_the_last_pass(gpu, ("cover", output), profiles, noise, images)
    }

    pub fn upright(
        gpu: &Gpu,
        output: wgpu::TextureFormat,
        profiles: &[Stored],
        noise: &[Image],
        images: &[Image],
    ) -> Self {
        Self::with_the_last_pass(gpu, ("cover_upright", output), profiles, noise, images)
    }

    fn with_the_last_pass(
        gpu: &Gpu,
        (cover, output): (&str, wgpu::TextureFormat),
        profiles: &[Stored],
        noise: &[Image],
        images: &[Image],
    ) -> Self {
        let mut shaders = Shaders::new(gpu);
        let entries = ["prefilter", "downsample", "upsample"].map(|entry| (entry, SCENE_FORMAT));
        let bloom = shaders.material(gpu, BLOOM, &entries);
        let uber = shaders.material_with(gpu, UBER, &[(cover, "uber", output), ("cover", "uber", SCENE_FORMAT)]);
        let blurs = ["circle_of_confusion", "prefilter", "bokeh", "tent"].map(|entry| (entry, SCENE_FORMAT));
        let blurs = shaders.material(gpu, DEPTH_OF_FIELD, &blurs);
        let passes = Passes {
            prefilter: bloom[0],
            downsample: bloom[1],
            upsample: bloom[2],
            generate: shaders.material(gpu, LUT_GENERATOR, &[("generate", SCENE_FORMAT)])[0],
            uber: uber[0],
            uber_to_antialias: uber[1],
            fxaa: shaders.material_with(gpu, FXAA, &[(cover, "fxaa", output)])[0],
            turn_over: shaders.material(gpu, "", &[("turn_over", output)])[0],
            depth_of_field: [blurs[0], blurs[1], blurs[2], blurs[3]],
        };
        let mut drawing = new_drawing();
        let mut pictures = HashMap::new();
        let mut spectrum = |profile: &Stored| {
            let image = &images[profile.chromatic_aberration?.spectrum?];
            let size = [image.width, image.height].map(|side| side as i32);
            let texture = drawing.enter(Surface { size, is_there: true, ..Surface::default() });
            pictures.insert(texture, upload(gpu, image).into());
            Some(texture)
        };
        let profiles = (0..).zip(profiles).map(|(instance, own)| {
            let spectrum = spectrum(own);
            PostProcessingProfile { instance, ..stored::profile(own, spectrum) }
        });
        let profiles = profiles.collect();
        let on_the_screen =
            Surface { format: Format::DefaultHdr, wrap: Wrap::Clamp, is_there: true, ..Surface::default() };
        let noise_of =
            |image: &Image| gpu.texture([image.width, image.height], wgpu::TextureFormat::R8Unorm, &image.levels[0]);
        Self {
            behaviour: PostProcessingBehaviour::default(),
            profiles,
            shown_profile: 0,
            source: drawing.enter(on_the_screen),
            destination: drawing.enter(on_the_screen),
            drawing,
            utils: GraphicsUtils::default(),
            shaders,
            passes,
            values: HashMap::new(),
            keywords: HashSet::new(),
            pictures,
            whole_bytes: HashSet::new(),
            noise: noise.iter().map(|image| noise_of(image).into()).collect(),
        }
    }

    pub fn show_with_profile(&mut self, index: usize) {
        self.shown_profile = index;
    }

    pub fn enable_antialiasing(&mut self, is_enabled: bool) {
        self.profiles.iter_mut().for_each(|profile| profile.antialiasing.enabled = is_enabled);
    }

    pub fn start_noise_again(&mut self) {
        self.behaviour.start_noise_again();
    }

    pub fn count_a_picture(&mut self) {
        self.behaviour.count_a_picture();
    }

    pub fn turn_over(
        &mut self,
        gpu: &Gpu,
        recording: &mut Recording,
        source: &Target,
        destination: &wgpu::TextureView,
    ) {
        self.shaders.blit(gpu, recording, self.passes.turn_over, &0_u128, &[source], destination);
    }

    pub fn on_render_image(
        &mut self,
        gpu: &Gpu,
        recording: &mut Recording,
        source: &Target,
        destination: &Target,
        offset_of_the_noise: [f32; 2],
    ) {
        self.look_at(source, destination);
        let Self { behaviour, profiles, drawing, utils, .. } = self;
        let profile = &mut profiles[self.shown_profile];
        let time = Time::default();
        behaviour.on_pre_cull(drawing, Some(profile), time);
        behaviour.on_pre_render(drawing, Some(profile), utils, time);
        let targets = (self.source, Some(self.destination));
        behaviour.on_render_image((drawing, Some(profile)), utils, time, targets, || offset_of_the_noise);
        behaviour.on_post_render(drawing, Some(profile), time);
        for call in std::mem::take(&mut self.drawing.calls) {
            self.follow(gpu, recording, call);
        }
        for texture in self.drawing.end_of_frame() {
            self.pictures.remove(&texture);
        }
    }

    fn look_at(&mut self, source: &Target, destination: &Target) {
        let size = source.size().map(|side| side as i32);
        if self.drawing.camera.size != size {
            self.drawing.camera.size = size;
            self.drawing.screen = size;
            for texture in self.drawing.forget_what_was_released() {
                self.pictures.remove(&texture);
            }
            self.shaders.forget_all();
        }
        for (texture, target) in [(self.source, source), (self.destination, destination)] {
            self.drawing.resize(texture, size);
            self.pictures.insert(texture, target.clone());
        }
    }

    fn follow(&mut self, gpu: &Gpu, recording: &mut Recording, call: Call) {
        match call {
            Call::Sets(material, name, value) => {
                self.values.insert((material, name), value);
            }
            Call::Enables(material, keyword) => {
                self.keywords.insert((material, keyword));
            }
            Call::ForgetsKeywords(material) => self.keywords.retain(|(own, _)| *own != material),
            Call::Takes(texture, _) | Call::MakesTarget(texture) => self.make_a_target(gpu, texture),
            Call::MakesPicture(texture, format) => self.make_a_picture(texture, format),
            Call::Paints(texture, size, colors) => self.paint(gpu, texture, size, &colors),
            Call::PaintsOne(texture, _, color) => self.paint(gpu, texture, [1, 1], &[color]),
            Call::LoadsNoise(texture, index) => {
                self.pictures.insert(texture, self.noise[index].clone());
            }
            Call::Draws { from, to: Some(to), material, pass } => self.draw(gpu, recording, (from, to), material, pass),
            Call::MakesMaterial(_)
            | Call::GivesBack(_)
            | Call::Filters(..)
            | Call::Wraps(..)
            | Call::SetsAnisotropy(..)
            | Call::Applies(..)
            | Call::KeepsDepth(_) => {}
            other => unreachable!("no effect of the game's profiles asks for {other:?}"),
        }
    }
}

impl ScreenEffects {
    fn make_a_target(&mut self, gpu: &Gpu, texture: Texture) {
        let size = self.drawing.size(texture).map(|side| side.max(1) as u32);
        self.pictures.entry(texture).or_insert_with(|| Target::new(gpu, size, SCENE_FORMAT));
    }

    fn make_a_picture(&mut self, texture: Texture, format: PictureFormat) {
        self.whole_bytes.extend((format != PictureFormat::RgbaHalf).then_some(texture));
    }

    fn paint(&mut self, gpu: &Gpu, texture: Texture, size: [i32; 2], colors: &[[f32; 4]]) {
        let size = size.map(|side| side as u32);
        let parts = colors.iter().flatten().copied();
        let picture = if self.whole_bytes.contains(&texture) {
            let bytes: Vec<u8> = parts.map(|part| (part * 255.0).round() as u8).collect();
            gpu.texture(size, wgpu::TextureFormat::Rgba8Unorm, &bytes)
        } else {
            let halves: Vec<u16> = parts.map(half).collect();
            gpu.texture(size, SCENE_FORMAT, bytemuck::cast_slice(&halves))
        };
        self.pictures.insert(texture, picture.into());
    }

    fn number(&self, material: &'static str, name: &'static str) -> f32 {
        match self.values.get(&(material, name)) {
            Some(Value::Float(number)) => *number,
            _ => 0.0,
        }
    }

    fn vector(&self, material: &'static str, name: &'static str) -> [f32; 4] {
        match self.values.get(&(material, name)) {
            Some(Value::Vector(vector)) => *vector,
            _ => [0.0; 4],
        }
    }

    fn picture(&self, material: &'static str, name: &'static str) -> Option<&Target> {
        match self.values.get(&(material, name)) {
            Some(Value::Texture(texture)) => self.pictures.get(texture.as_ref()?),
            _ => None,
        }
    }

    fn has(&self, material: &'static str, keyword: &'static str) -> bool {
        self.keywords.contains(&(material, keyword))
    }

    fn draw(
        &mut self,
        gpu: &Gpu,
        recording: &mut Recording,
        (from, to): (Option<Texture>, Texture),
        material: &'static str,
        pass: i32,
    ) {
        let target = self.pictures[&to].view.clone();
        let main = from.map(|from| self.pictures[&from].clone());
        let is_last = to == self.destination;
        match (material, main) {
            (super::bloom_component::SHADER, Some(main)) => self.bloom(gpu, recording, &main, &target, pass),
            (super::depth_of_field_component::SHADER, main) => self.blur(gpu, recording, main.as_ref(), &target, pass),
            (super::color_grading_component::SHADER, _) => self.generate_the_lut(gpu, recording, &target),
            (super::fxaa_component::SHADER, Some(main)) => self.antialias(gpu, recording, &main, &target),
            (UBER_SHADER, Some(main)) => {
                let pass = if is_last { self.passes.uber } else { self.passes.uber_to_antialias };
                self.put_together(gpu, recording, &main, &target, pass);
            }
            _ => unreachable!("no effect of the game's profiles draws with {material}"),
        }
    }

    fn bloom(&mut self, gpu: &Gpu, recording: &mut Recording, main: &Target, to: &wgpu::TextureView, pass: i32) {
        const SHADER: &str = super::bloom_component::SHADER;
        let settings = BloomSettings {
            curve: first(self.vector(SHADER, "_Curve")),
            threshold: self.number(SHADER, "_Threshold"),
            main_texel: texel_of(main),
            prefilter_offset: self.number(SHADER, "_PrefilterOffs"),
            sample_scale: self.number(SHADER, "_SampleScale"),
        };
        let base = self.picture(SHADER, "_BaseTex").filter(|_| pass == 3).unwrap_or(main).clone();
        let pass = [self.passes.prefilter, self.passes.downsample, self.passes.downsample, self.passes.upsample]
            [pass as usize];
        self.shaders.blit(gpu, recording, pass, &settings, &[main, &base], to);
    }

    fn blur(&mut self, gpu: &Gpu, recording: &mut Recording, main: Option<&Target>, to: &wgpu::TextureView, pass: i32) {
        const SHADER: &str = super::depth_of_field_component::SHADER;
        let [circle_of_confusion, prefilter, bokeh, tent] = self.passes.depth_of_field;
        let settings = DepthOfFieldSettings {
            main_texel: main.map_or([0.0; 2], texel_of),
            distance: self.number(SHADER, "_Distance"),
            lens: self.number(SHADER, "_LensCoeff"),
            largest_circle: self.number(SHADER, "_MaxCoC"),
            circles: self.number(SHADER, "_RcpMaxCoC"),
            squeezed: self.number(SHADER, "_RcpAspect"),
            padding: 0,
        };
        let circles = self.picture(SHADER, "_CoCTex").cloned();
        let textures: Vec<&Target> = main.into_iter().chain(&circles).collect();
        let (pass, textures) = match pass {
            0 => (circle_of_confusion, &[][..]),
            2 => (prefilter, &textures[..]),
            6 => (bokeh, &textures[..]),
            7 => (tent, &textures[..]),
            _ => unreachable!("no profile of the game blurs with pass {pass}"),
        };
        self.shaders.blit(gpu, recording, pass, &settings, textures, to);
    }

    fn generate_the_lut(&mut self, gpu: &Gpu, recording: &mut Recording, to: &wgpu::TextureView) {
        const SHADER: &str = super::color_grading_component::SHADER;
        let vector = |name| self.vector(SHADER, name);
        let [red, green, blue, _] = vector("_Slope");
        let settings = LutSettings {
            balance: vector("_Balance"),
            lift: vector("_Lift"),
            inverse_gamma: vector("_InvGamma"),
            gain: vector("_Gain"),
            offset: vector("_Offset"),
            power: vector("_Power"),
            slope_and_hue_shift: [red, green, blue, self.number(SHADER, "_HueShift")],
            channel_mixer: ["_ChannelMixerRed", "_ChannelMixerGreen", "_ChannelMixerBlue"].map(vector),
            neutral_1: vector("_NeutralTonemapperParams1"),
            neutral_2: vector("_NeutralTonemapperParams2"),
            lut: vector("_LutParams"),
            saturation: self.number(SHADER, "_Saturation"),
            contrast: self.number(SHADER, "_Contrast"),
            padding: [0; 2],
        };
        let Some(curves) = self.picture(SHADER, "_Curves").cloned() else { return };
        self.shaders.blit(gpu, recording, self.passes.generate, &settings, &[&curves], to);
    }

    fn dithering_of(&self, material: &'static str) -> Option<([f32; 4], Target)> {
        let noise = self.picture(material, "_DitheringTex").filter(|_| self.has(material, "DITHERING"))?;
        Some((self.vector(material, "_DitheringCoords"), noise.clone()))
    }

    fn antialias(&mut self, gpu: &Gpu, recording: &mut Recording, main: &Target, to: &wgpu::TextureView) {
        const SHADER: &str = super::fxaa_component::SHADER;
        let dithering = self.dithering_of(SHADER);
        let settings = FxaaSettings {
            dithering: dithering.as_ref().map_or([0.0; 4], |(place, _)| *place),
            quality: first(self.vector(SHADER, "_QualitySettings")),
            has_dithering: u32::from(dithering.is_some()),
        };
        let noise = dithering.as_ref().map_or(main, |(_, noise)| noise);
        self.shaders.blit(gpu, recording, self.passes.fxaa, &settings, &[main, main, main, noise], to);
    }

    fn put_together(
        &mut self,
        gpu: &Gpu,
        recording: &mut Recording,
        main: &Target,
        to: &wgpu::TextureView,
        pass: Pass,
    ) {
        let vector = |name| self.vector(UBER_SHADER, name);
        let picture = |name| self.picture(UBER_SHADER, name).cloned();
        let (Some(glow), Some(lut)) = (picture("_BloomTex"), picture("_LogLut")) else { return };
        let has_fringes = self.has(UBER_SHADER, "CHROMATIC_ABERRATION");
        let has_vignette = self.has(UBER_SHADER, "VIGNETTE_CLASSIC");
        let is_blurred = self.has(UBER_SHADER, "DEPTH_OF_FIELD");
        let spectrum = picture("_ChromaticAberration_Spectrum").filter(|_| has_fringes);
        let dithering = self.dithering_of(UBER_SHADER);
        let [across, up, last_row, _] = vector("_LogLut_Params");
        let settings = UberSettings {
            vignette_color: if has_vignette { vector("_Vignette_Color") } else { [0.0; 4] },
            vignette: if has_vignette { vector("_Vignette_Settings") } else { [0.0; 4] },
            log_lut: [across, up, last_row, self.number(UBER_SHADER, "_ExposureEV")],
            dithering: dithering.as_ref().map_or([0.0; 4], |(place, _)| *place),
            vignette_center: first(vector("_Vignette_Center")),
            bloom_texel: texel_of(&glow),
            bloom: first(vector("_Bloom_Settings")),
            main_size: main.size().map(|side| side as f32),
            chromatic_aberration: if has_fringes {
                self.number(UBER_SHADER, "_ChromaticAberration_Amount")
            } else {
                0.0
            },
            largest_circle: if is_blurred { vector("_DepthOfFieldParams")[2] } else { 0.0 },
            edge_of_a_circle: texel_of(main)[1] * 2.0,
            has_vignette: u32::from(has_vignette),
            has_dithering: u32::from(dithering.is_some()),
            padding: [0; 3],
        };
        let noise = dithering.as_ref().map_or(main, |(_, noise)| noise);
        let spectrum = spectrum.as_ref().unwrap_or(main);
        let [blurred, circles] =
            ["_DepthOfFieldTex", "_DepthOfFieldCoCTex"].map(|name| picture(name).filter(|_| is_blurred));
        let blurs = [blurred.as_ref().unwrap_or(main), circles.as_ref().unwrap_or(main)];
        let textures = [main, &glow, &lut, noise, spectrum, blurs[0], blurs[1]];
        self.shaders.blit(gpu, recording, pass, &settings, &textures, to);
    }
}

fn texel_of(target: &Target) -> [f32; 2] {
    target.size().map(|side| 1.0 / side as f32)
}
