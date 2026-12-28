use bytemuck::{Pod, Zeroable};
use glam::Vec4;
use sf_maps::UnityRandom;
use sf_maps::draw::Image;

use super::{Gpu, SCENE_FORMAT, view_of};
use crate::grading::{Grading, SLICES};

const DEEPEST: usize = 16;

pub struct Look {
    pub bloom_intensity: f32,
    pub bloom_threshold: f32,
    pub bloom_radius: f32,
    pub exposure_stops: f32,
    pub grading: Grading,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Settings {
    threshold: f32,
    sample_scale: f32,
    bloom: f32,
    exposure: f32,
    dither_scale: [f32; 2],
    dither_offset: [f32; 2],
}

struct Targets {
    prefiltered: wgpu::Texture,
    shrunk: Vec<wgpu::Texture>,
    grown: Vec<wgpu::Texture>,
}

struct Noise {
    texture: wgpu::Texture,
    size: [u32; 2],
}

pub struct Effects {
    look: Look,
    layout: wgpu::BindGroupLayout,
    smooth_sampler: wgpu::Sampler,
    noise_sampler: wgpu::Sampler,
    grading: wgpu::Texture,
    noise: Vec<Noise>,
    noise_index: usize,
    random: UnityRandom,
    random_seed: Option<i32>,
    settings: wgpu::Buffer,
    prefilter: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    grow: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    targets: Option<([u32; 2], Targets)>,
}

fn steps_and_scale(look: &Look, height: u32) -> (usize, f32) {
    let depth = ((height / 2) as f32).log2() + look.bloom_radius - 8.0;
    ((depth as usize).clamp(1, DEEPEST), 0.5 + depth - depth.trunc())
}

impl Targets {
    fn new(gpu: &Gpu, look: &Look, [width, height]: [u32; 2]) -> Self {
        let halved = |[width, height]: [u32; 2]| [(width / 2).max(1), (height / 2).max(1)];
        let mut size = halved([width, height]);
        let prefiltered = gpu.target(size, SCENE_FORMAT);
        let mut shrunk = Vec::new();
        for _ in 0..steps_and_scale(look, height).0 {
            size = halved(size);
            shrunk.push(gpu.target(size, SCENE_FORMAT));
        }
        let grown = shrunk[..shrunk.len() - 1]
            .iter()
            .map(|level| gpu.target([level.width(), level.height()], SCENE_FORMAT))
            .collect();
        Self { prefiltered, shrunk, grown }
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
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

fn grading_table(gpu: &Gpu, table: &[Vec4]) -> wgpu::Texture {
    let bytes: Vec<u16> = table.iter().flat_map(|color| color.to_array().map(half)).collect();
    write(gpu, [(SLICES * SLICES) as u32, SLICES as u32], SCENE_FORMAT, 8, bytemuck::cast_slice(&bytes))
}

fn write(gpu: &Gpu, [width, height]: [u32; 2], format: wgpu::TextureFormat, texel: u32, bytes: &[u8]) -> wgpu::Texture {
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * texel), rows_per_image: None };
    gpu.queue.write_texture(texture.as_image_copy(), bytes, layout, size);
    texture
}

impl Effects {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat, look: Look, noise: &[Image], random_seed: Option<i32>) -> Self {
        assert!(!noise.is_empty(), "dither textures are required");
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                sampler_entry(1),
                texture_entry(2),
                texture_entry(3),
                texture_entry(4),
                texture_entry(5),
                sampler_entry(6),
            ],
        });
        let shader = gpu.device.create_shader_module(wgpu::include_wgsl!("../shaders/effects.wgsl"));
        let pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effects"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str, format| {
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("cover"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = |address: wgpu::AddressMode, filter: wgpu::FilterMode| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: filter,
                min_filter: filter,
                ..wgpu::SamplerDescriptor::default()
            })
        };
        let noise = noise
            .iter()
            .map(|image| Noise {
                texture: write(gpu, [image.width, image.height], wgpu::TextureFormat::R8Unorm, 1, &image.levels[0]),
                size: [image.width, image.height],
            })
            .collect();
        Self {
            grading: grading_table(gpu, &look.grading.table()),
            noise,
            noise_index: 0,
            random: UnityRandom::new(random_seed.unwrap_or(1234)),
            random_seed,
            settings: gpu.buffer(wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&Settings::zeroed())),
            smooth_sampler: sampler(wgpu::AddressMode::ClampToEdge, wgpu::FilterMode::Linear),
            noise_sampler: sampler(wgpu::AddressMode::Repeat, wgpu::FilterMode::Nearest),
            prefilter: pipeline("prefilter", SCENE_FORMAT),
            shrink: pipeline("shrink", SCENE_FORMAT),
            grow: pipeline("grow", SCENE_FORMAT),
            finish: pipeline("finish", output),
            copy: pipeline("copy", output),
            targets: None,
            layout,
            look,
        }
    }

    fn pass(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        [source, other]: [&wgpu::Texture; 2],
        target: &wgpu::TextureView,
    ) {
        let texture =
            |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        let sampler =
            |binding, sampler| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(sampler) };
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.settings.as_entire_binding() },
                sampler(1, &self.smooth_sampler),
                texture(2, &view_of(source)),
                texture(3, &view_of(other)),
                texture(4, &view_of(&self.grading)),
                texture(5, &view_of(&self.noise[self.noise_index].texture)),
                sampler(6, &self.noise_sampler),
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn copy(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::Texture,
        target: &wgpu::TextureView,
    ) {
        self.noise_index = 0;
        self.pass(gpu, encoder, &self.copy, [scene, scene], target);
    }

    pub fn apply(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::Texture,
        target: &wgpu::TextureView,
    ) {
        let size = [scene.width(), scene.height()];
        if self.targets.as_ref().is_none_or(|(held, _)| *held != size) {
            self.targets = Some((size, Targets::new(gpu, &self.look, size)));
        }
        let Some((_, targets)) = &self.targets else { return };
        if let Some(seed) = self.random_seed {
            self.random = UnityRandom::new(seed);
        }
        self.noise_index = (self.noise_index + 1) % self.noise.len();
        let noise = &self.noise[self.noise_index];
        let dither_offset = [self.random.value(), self.random.value()];
        let settings = Settings {
            threshold: self.look.bloom_threshold,
            sample_scale: steps_and_scale(&self.look, size[1]).1,
            bloom: self.look.bloom_intensity,
            exposure: self.look.exposure_stops.exp2(),
            dither_scale: [size[0] as f32 / noise.size[0] as f32, size[1] as f32 / noise.size[1] as f32],
            dither_offset,
        };
        gpu.queue.write_buffer(&self.settings, 0, bytemuck::bytes_of(&settings));
        self.pass(gpu, encoder, &self.prefilter, [scene, scene], &view_of(&targets.prefiltered));
        let mut last = &targets.prefiltered;
        for level in &targets.shrunk {
            self.pass(gpu, encoder, &self.shrink, [last, last], &view_of(level));
            last = level;
        }
        for (level, target) in targets.shrunk.iter().zip(&targets.grown).rev() {
            self.pass(gpu, encoder, &self.grow, [last, level], &view_of(target));
            last = target;
        }
        self.pass(gpu, encoder, &self.finish, [last, scene], target);
    }
}
