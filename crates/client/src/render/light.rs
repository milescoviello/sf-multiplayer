use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use sf_maps::draw::{Cubemap, SceneLight};

use super::{Gpu, Uploads};

#[derive(Clone, Copy, Debug)]
pub struct SeenInTheLight {
    pub eye: Vec3,
    pub toward_the_lamp: Vec3,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    ambient: [[f32; 4]; 7],
    eye: [f32; 4],
    toward_the_lamp: [f32; 4],
    lamp_color: [f32; 4],
}

pub struct Light {
    pub(super) group: wgpu::BindGroup,
    pub(super) layout: wgpu::PipelineLayout,
    buffer: wgpu::Buffer,
    numbers: Numbers,
}

fn get_shader_constants_from_normalized_sh(probe: &[[f32; 9]; 3]) -> [[f32; 4]; 7] {
    let even = probe.map(|sh| [sh[3], sh[1], sh[2], sh[0] - sh[6]]);
    let curved = probe.map(|sh| [sh[4], sh[5], sh[6] * 3.0, sh[7]]);
    let [red, green, blue] = probe.map(|sh| sh[8]);
    [even[0], even[1], even[2], curved[0], curved[1], curved[2], [red, green, blue, 1.0]]
}

fn upload(gpu: &Gpu, cubemap: &Cubemap) -> wgpu::TextureView {
    const SIDES: u32 = 6;
    const BLOCK: u32 = 4;
    const BLOCK_BYTES: u32 = 16;
    let size = wgpu::Extent3d { width: cubemap.width, height: cubemap.width, depth_or_array_layers: SIDES };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("reflection"),
        size,
        mip_level_count: cubemap.levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bc6hRgbUfloat,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut rest = &cubemap.sides_in_bc6h[..];
    for (side, mip_level) in (0..SIDES).flat_map(|side| (0..cubemap.levels).map(move |level| (side, level))) {
        let blocks = (cubemap.width >> mip_level).max(1).div_ceil(BLOCK);
        let bytes_per_row = blocks * BLOCK_BYTES;
        let (own, after) = rest.split_at((blocks * bytes_per_row) as usize);
        let origin = wgpu::Origin3d { x: 0, y: 0, z: side };
        let layout =
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: None };
        let [width, height] = [blocks * BLOCK; 2];
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level, origin, ..texture.as_image_copy() },
            own,
            layout,
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        rest = after;
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..wgpu::TextureViewDescriptor::default()
    })
}

fn group_layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let numbers = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let reflection = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::Cube,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("light"),
        entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, numbers),
            entry(1, wgpu::ShaderStages::FRAGMENT, reflection),
            entry(2, wgpu::ShaderStages::FRAGMENT, sampler),
        ],
    })
}

impl Light {
    pub(super) fn new(gpu: &Gpu, light: &SceneLight, others: [&wgpu::BindGroupLayout; 2]) -> Self {
        let [red, green, blue] = light.lamp_color;
        let numbers = Numbers {
            ambient: get_shader_constants_from_normalized_sh(&light.ambient_probe),
            eye: [0.0; 4],
            toward_the_lamp: [0.0; 4],
            lamp_color: [red, green, blue, 0.0],
        };
        let buffer = gpu.buffer(wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&numbers));
        let own = group_layout(gpu);
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light"),
            layout: &own,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&upload(gpu, &light.reflection)),
                },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let [camera, images] = others;
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("surfaces in the light"),
            bind_group_layouts: &[Some(camera), Some(images), Some(&own)],
            immediate_size: 0,
        });
        Self { group, layout, buffer, numbers }
    }

    pub fn see(&self, uploads: &mut Uploads, SeenInTheLight { eye, toward_the_lamp }: SeenInTheLight) {
        let [eye, toward_the_lamp] = [eye, toward_the_lamp].map(|own| own.extend(1.0).to_array());
        uploads.change(&self.buffer, bytemuck::bytes_of(&Numbers { eye, toward_the_lamp, ..self.numbers }));
    }
}
