use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

use sf_maps::draw::SceneLight;

use super::images::Images;
use super::light::Light;
use super::{DEPTH_FORMAT, Gpu, SCENE_FORMAT};

/// The engine keeps the color of a sprite in the bytes of its corners.
pub fn in_a_byte(color: f32) -> f32 {
    (color.clamp(0.0, 1.0) * 255.0 + 0.5).floor() / 255.0
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [u8; 4],
    pub uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    pub rows: [[f32; 4]; 3],
    pub color: [f32; 4],
    pub emission: [f32; 4],
    pub uv_scale_offset: [f32; 4],
    pub metallic_cutoff_smoothness: [f32; 3],
    pub is_batched: u32,
}

const VERTEX_PARTS: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32x2];
const INSTANCE_PARTS: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x3,
    11 => Uint32
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shading {
    Unlit,
    Sprite,
    Standard,
    StandardInTheLight,
    StandardFade,
    StandardTransparent,
    ParticleBlended,
    ParticleAdditive,
    ParticleSoftAdditive,
    ParticlePremultiplied,
    Letters,
    Picture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Surface {
    pub shading: Shading,
    pub mirrored: bool,
}

pub struct Surfaces {
    pub images: Images,
    camera_layout: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipelines: HashMap<Surface, wgpu::RenderPipeline>,
    light: Option<Light>,
}

fn added(src_factor: wgpu::BlendFactor, dst_factor: wgpu::BlendFactor) -> wgpu::BlendState {
    let part = wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
    wgpu::BlendState { color: part, alpha: part }
}

impl Shading {
    fn entry(self) -> &'static str {
        match self {
            Self::Unlit => "unlit",
            Self::Sprite => "sprite",
            Self::Standard => "standard",
            Self::StandardInTheLight => "standard_in_the_light",
            Self::StandardFade => "standard_fade",
            Self::StandardTransparent => "standard_transparent",
            Self::ParticleBlended | Self::ParticleAdditive => "particle",
            Self::ParticleSoftAdditive => "particle_soft",
            Self::ParticlePremultiplied => "particle_premultiplied",
            Self::Letters => "letters",
            Self::Picture => "picture",
        }
    }

    pub fn is_see_through(self) -> bool {
        !matches!(self, Self::Unlit | Self::Standard | Self::StandardInTheLight)
    }

    fn blend(self) -> Option<wgpu::BlendState> {
        match self {
            Self::Unlit | Self::Standard | Self::StandardInTheLight => None,
            Self::Sprite | Self::StandardTransparent | Self::ParticlePremultiplied | Self::Letters => {
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)
            }
            Self::StandardFade | Self::ParticleBlended | Self::Picture => Some(wgpu::BlendState::ALPHA_BLENDING),
            Self::ParticleAdditive => Some(added(wgpu::BlendFactor::SrcAlpha, wgpu::BlendFactor::One)),
            Self::ParticleSoftAdditive => Some(added(wgpu::BlendFactor::One, wgpu::BlendFactor::OneMinusSrc)),
        }
    }

    pub fn uses_particle_colour(self) -> bool {
        !matches!(
            self,
            Self::Unlit | Self::Standard | Self::StandardInTheLight | Self::StandardFade | Self::StandardTransparent
        )
    }

    fn shows_both_sides(self) -> bool {
        self.uses_particle_colour()
    }
}

impl Surfaces {
    pub fn new(gpu: &Gpu) -> Self {
        let images = Images::new(gpu);
        let camera_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("surfaces"),
            bind_group_layouts: &[Some(&camera_layout), Some(&images.layout)],
            immediate_size: 0,
        });
        let shader = gpu.device.create_shader_module(wgpu::include_wgsl!("../shaders/surface.wgsl"));
        Self { images, camera_layout, layout, shader, pipelines: HashMap::new(), light: None }
    }

    pub fn camera(&self, gpu: &Gpu, buffer: &wgpu::Buffer) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera"),
            layout: &self.camera_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        })
    }

    pub fn stand_in_the_light(&mut self, gpu: &Gpu, light: Option<&SceneLight>) {
        self.light = light.map(|light| Light::new(gpu, light, [&self.camera_layout, &self.images.layout]));
        let lit = |surface: &Surface| surface.shading == Shading::Standard;
        let surfaces: Vec<_> = self.pipelines.keys().copied().filter(lit).collect();
        for surface in surfaces {
            self.prepare(gpu, surface);
        }
    }

    pub fn light(&self) -> Option<&Light> {
        self.light.as_ref()
    }

    fn in_the_light(&self, surface: Surface) -> Surface {
        match surface.shading {
            Shading::Standard if self.light.is_some() => Surface { shading: Shading::StandardInTheLight, ..surface },
            _ => surface,
        }
    }

    pub fn prepare(&mut self, gpu: &Gpu, surface: Surface) {
        let surface = self.in_the_light(surface);
        if !self.pipelines.contains_key(&surface) {
            let pipeline = self.pipeline(gpu, surface);
            self.pipelines.insert(surface, pipeline);
        }
    }

    pub fn begin(&self, pass: &mut wgpu::RenderPass<'_>, surface: Surface) {
        let surface = self.in_the_light(surface);
        pass.set_pipeline(&self.pipelines[&surface]);
        if let (Shading::StandardInTheLight, Some(light)) = (surface.shading, &self.light) {
            pass.set_bind_group(2, &light.group, &[]);
        }
    }

    fn pipeline(&self, gpu: &Gpu, Surface { shading, mirrored }: Surface) -> wgpu::RenderPipeline {
        let light = self.light.as_ref().filter(|_| shading == Shading::StandardInTheLight);
        let front_face = if mirrored { wgpu::FrontFace::Cw } else { wgpu::FrontFace::Ccw };
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX_PARTS,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &INSTANCE_PARTS,
            }),
        ];
        gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(shading.entry()),
            layout: Some(light.map_or(&self.layout, |light| &light.layout)),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some(if light.is_some() { "place_in_the_light" } else { "place" }),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                front_face,
                cull_mode: (!shading.shows_both_sides()).then_some(wgpu::Face::Back),
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(!shading.is_see_through()),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some(shading.entry()),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: shading.blend(),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}
