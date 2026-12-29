use bytemuck::Pod;

use crate::render::{Gpu, view_of};

pub const MOST_TEXTURES: usize = 5;
const FIRST_TEXTURE: u32 = 3;
const BLIT: &str = include_str!("../shaders/post_processing/blit.wgsl");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pass(usize);

pub struct GraphicsUtils {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    smooth_sampler: wgpu::Sampler,
    point_sampler: wgpu::Sampler,
    white_texture: wgpu::Texture,
    pipelines: Vec<wgpu::RenderPipeline>,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None }
}

impl GraphicsUtils {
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
            white_texture: gpu.texture([1, 1], wgpu::TextureFormat::Rgba8Unorm, &[255; 4]),
            pipelines: Vec::new(),
            layout,
        }
    }

    pub fn material(&mut self, gpu: &Gpu, source: &str, passes: &[(&str, wgpu::TextureFormat)]) -> Vec<Pass> {
        let shader = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post effects"),
            source: wgpu::ShaderSource::Wgsl(format!("{BLIT}\n{source}").into()),
        });
        let first = self.pipelines.len();
        for (entry_point, format) in passes {
            self.pipelines.push(self.pipeline(gpu, &shader, entry_point, *format));
        }
        (first..self.pipelines.len()).map(Pass).collect()
    }

    fn pipeline(
        &self,
        gpu: &Gpu,
        module: &wgpu::ShaderModule,
        entry_point: &str,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry_point),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("cover"),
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

    pub fn blit(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        Pass(pass): Pass,
        settings: &impl Pod,
        textures: &[&wgpu::Texture],
        destination: &wgpu::TextureView,
    ) {
        let settings = gpu.buffer(wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(settings));
        let views: Vec<_> = (0..MOST_TEXTURES)
            .map(|index| view_of(textures.get(index).copied().unwrap_or(&self.white_texture)))
            .collect();
        let sampler =
            |binding, sampler| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(sampler) };
        let views = (FIRST_TEXTURE..).zip(&views).map(|(binding, view)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        });
        let entries: Vec<_> = [
            wgpu::BindGroupEntry { binding: 0, resource: settings.as_entire_binding() },
            sampler(1, &self.smooth_sampler),
            sampler(2, &self.point_sampler),
        ]
        .into_iter()
        .chain(views)
        .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        });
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
        pass_encoder.set_pipeline(&self.pipelines[pass]);
        pass_encoder.set_bind_group(0, &group, &[]);
        pass_encoder.draw(0..6, 0..1);
    }
}
