use std::collections::HashMap;
use std::collections::hash_map::Entry;

use bytemuck::Pod;

use crate::render::{Gpu, Recording, Target};

const MOST_TEXTURES: usize = 7;
const FIRST_TEXTURE: u32 = 3;
const BLIT: &str = include_str!("../shaders/post_processing/blit.wgsl");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pass(usize);

struct Step {
    settings: Vec<u8>,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

pub struct Shaders {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    smooth_sampler: wgpu::Sampler,
    point_sampler: wgpu::Sampler,
    white_texture: Target,
    pipelines: Vec<wgpu::RenderPipeline>,
    steps: HashMap<(Pass, [wgpu::TextureView; MOST_TEXTURES]), Step>,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None }
}

impl Step {
    fn new(
        gpu: &Gpu,
        layout: &wgpu::BindGroupLayout,
        [smooth, point]: [&wgpu::Sampler; 2],
        views: &[wgpu::TextureView; MOST_TEXTURES],
        settings: &[u8],
    ) -> Self {
        let buffer = gpu.buffer(wgpu::BufferUsages::UNIFORM, settings);
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let views = (FIRST_TEXTURE..).zip(views);
        let entries: Vec<_> = [
            entry(0, buffer.as_entire_binding()),
            entry(1, wgpu::BindingResource::Sampler(smooth)),
            entry(2, wgpu::BindingResource::Sampler(point)),
        ]
        .into_iter()
        .chain(views.map(|(binding, view)| entry(binding, wgpu::BindingResource::TextureView(view))))
        .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries });
        Self { settings: settings.to_vec(), buffer, group }
    }
}

impl Shaders {
    pub fn new(gpu: &Gpu) -> Self {
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let textures = (FIRST_TEXTURE..).take(MOST_TEXTURES).map(|binding| entry(binding, texture));
        let entries: Vec<_> =
            [entry(0, uniform), entry(1, sampler), entry(2, sampler)].into_iter().chain(textures).collect();
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post effects"),
            entries: &entries,
        });
        let sampler = |address: wgpu::AddressMode, filter: wgpu::FilterMode| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: filter,
                min_filter: filter,
                ..wgpu::SamplerDescriptor::default()
            })
        };
        Self {
            pipeline_layout: gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("post effects"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            }),
            smooth_sampler: sampler(wgpu::AddressMode::ClampToEdge, wgpu::FilterMode::Linear),
            point_sampler: sampler(wgpu::AddressMode::Repeat, wgpu::FilterMode::Nearest),
            white_texture: gpu.texture([1, 1], wgpu::TextureFormat::Rgba8Unorm, &[255; 4]).into(),
            pipelines: Vec::new(),
            steps: HashMap::new(),
            layout,
        }
    }

    pub fn material(&mut self, gpu: &Gpu, source: &str, passes: &[(&str, wgpu::TextureFormat)]) -> Vec<Pass> {
        let passes: Vec<_> = passes.iter().map(|(entry_point, format)| ("cover", *entry_point, *format)).collect();
        self.material_with(gpu, source, &passes)
    }

    pub fn material_with(
        &mut self,
        gpu: &Gpu,
        source: &str,
        passes: &[(&str, &str, wgpu::TextureFormat)],
    ) -> Vec<Pass> {
        let shader = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post effects"),
            source: wgpu::ShaderSource::Wgsl(format!("{BLIT}\n{source}").into()),
        });
        let first = self.pipelines.len();
        for (cover, entry_point, format) in passes {
            self.pipelines.push(self.pipeline(gpu, &shader, cover, entry_point, *format));
        }
        (first..self.pipelines.len()).map(Pass).collect()
    }

    fn pipeline(
        &self,
        gpu: &Gpu,
        module: &wgpu::ShaderModule,
        cover: &str,
        entry_point: &str,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry_point),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(cover),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    pub fn forget_all(&mut self) {
        self.steps.clear();
    }

    pub fn blit(
        &mut self,
        gpu: &Gpu,
        Recording { encoder, uploads }: &mut Recording,
        pass: Pass,
        settings: &impl Pod,
        textures: &[&Target],
        destination: &wgpu::TextureView,
    ) {
        let settings = bytemuck::bytes_of(settings);
        let views =
            std::array::from_fn(|index| textures.get(index).map_or(&self.white_texture, |own| *own).view.clone());
        let step = match self.steps.entry((pass, views)) {
            Entry::Occupied(step) => step.into_mut(),
            Entry::Vacant(place) => {
                let samplers = [&self.smooth_sampler, &self.point_sampler];
                let step = Step::new(gpu, &self.layout, samplers, &place.key().1, settings);
                place.insert(step)
            }
        };
        if step.settings != settings {
            uploads.change(&step.buffer, settings);
            step.settings.copy_from_slice(settings);
        }
        let mut pass_encoder = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: destination,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        pass_encoder.set_pipeline(&self.pipelines[pass.0]);
        pass_encoder.set_bind_group(0, &step.group, &[]);
        pass_encoder.draw(0..6, 0..1);
    }
}
