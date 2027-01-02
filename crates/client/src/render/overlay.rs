use bytemuck::{Pod, Zeroable};
use glam::Vec2;
use sf_maps::draw::Image;

use super::images::Images;
use super::{Gpu, Recording};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Corner {
    clip: [f32; 2],
    uv: [f32; 2],
}

const CORNER_PARTS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2];

pub struct Overlay {
    pipeline: wgpu::RenderPipeline,
    image: Option<wgpu::BindGroup>,
    pub corners: Option<[Vec2; 4]>,
}

impl Overlay {
    pub fn new(gpu: &Gpu, images: &Images, format: wgpu::TextureFormat) -> Self {
        let shader = gpu.device.create_shader_module(wgpu::include_wgsl!("../shaders/overlay.wgsl"));
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(&images.layout)],
            immediate_size: 0,
        });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("place"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Corner>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &CORNER_PARTS,
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("picture"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    ..format.into()
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, image: None, corners: None }
    }

    pub fn show(&mut self, gpu: &Gpu, images: &Images, image: Option<&Image>) {
        self.image = image.map(|image| images.group(gpu, Some(image)));
    }

    pub fn draw(&self, gpu: &Gpu, recording: &mut Recording, target: &wgpu::TextureView, size: [u32; 2]) {
        const UVS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let (Some(image), Some(corners)) = (&self.image, self.corners) else { return };
        let size = Vec2::new(size[0] as f32, size[1] as f32);
        let corner = |at: usize| Corner { clip: (corners[at] / size * 2.0 - 1.0).to_array(), uv: UVS[at] };
        let corners = recording.uploads.put(gpu, bytemuck::cast_slice(&[0, 1, 2, 2, 3, 0].map(corner)));
        let mut pass = recording.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, image, &[]);
        pass.set_vertex_buffer(0, corners.slice());
        pass.draw(0..6, 0..1);
    }
}
