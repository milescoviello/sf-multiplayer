use glam::{Affine3A, Vec3};

use super::Gpu;
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};

const WIDTH: f32 = 0.5;
const HEIGHT: f32 = 1.4;

pub struct Marker {
    pub position: [f32; 2],
    pub color: [f32; 4],
}

pub struct Markers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
}

fn quad() -> ([Vertex; 4], [u32; 6]) {
    let corner =
        |y: f32, z: f32| Vertex { position: [0.0, y, z], normal: [-1.0, 0.0, 0.0], color: [255; 4], uv: [0.0, 0.0] };
    let (half_width, half_height) = (WIDTH / 2.0, HEIGHT / 2.0);
    let vertices = [
        corner(-half_height, -half_width),
        corner(-half_height, half_width),
        corner(half_height, half_width),
        corner(half_height, -half_width),
    ];
    (vertices, [0, 1, 2, 0, 2, 3])
}

fn instance(marker: &Marker) -> Instance {
    let world = Affine3A::from_translation(Vec3::new(0.0, marker.position[0], marker.position[1]));
    let rows = glam::Mat4::from(world).transpose();
    Instance {
        rows: [rows.x_axis.into(), rows.y_axis.into(), rows.z_axis.into()],
        color: marker.color,
        emission: [0.0; 4],
        uv_scale_offset: [0.0; 4],
        metallic_cutoff: [0.0; 2],
    }
}

impl Markers {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces) -> Self {
        surfaces.prepare(gpu, Surface { shading: Shading::Unlit, mirrored: false });
        let (vertices, indices) = quad();
        Self {
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&vertices)),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)),
            instances: gpu.buffer(wgpu::BufferUsages::VERTEX, &[]),
        }
    }

    pub fn draw(&mut self, gpu: &Gpu, surfaces: &Surfaces, pass: &mut wgpu::RenderPass<'_>, markers: &[Marker]) {
        if markers.is_empty() {
            return;
        }
        let instances: Vec<Instance> = markers.iter().map(instance).collect();
        self.instances = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&instances));
        pass.set_pipeline(surfaces.of(Surface { shading: Shading::Unlit, mirrored: false }));
        pass.set_bind_group(1, &surfaces.images.group(gpu, None), &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..6, 0, 0..markers.len() as u32);
    }
}
