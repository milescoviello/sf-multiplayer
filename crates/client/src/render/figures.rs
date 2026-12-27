use glam::{Affine3A, Mat4};
use sf_maps::draw::{Art, Mesh, Scene};

use super::Gpu;
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};
use crate::arena::Limbs;
use crate::figure::{Figure, Held};

const FLAT: Surface = Surface { shading: Shading::Sprite, mirrored: false };

pub struct Player {
    pub limbs: Limbs,
    pub aim: [f32; 2],
    pub weapon: Option<u8>,
    pub color: [f32; 4],
}

pub struct Posed {
    pose: Vec<Affine3A>,
    color: [f32; 4],
    pub held: Option<Held>,
}

struct HeadShape {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    image: wgpu::BindGroup,
}

pub struct Figures {
    figure: Figure,
    head: Option<HeadShape>,
    plain: wgpu::BindGroup,
}

fn instance(world: Affine3A, color: [f32; 4]) -> Instance {
    let rows = Mat4::from(world).transpose();
    let rows = [rows.x_axis.into(), rows.y_axis.into(), rows.z_axis.into()];
    Instance { rows, color, emission: [0.0; 4], uv_scale_offset: [1.0, 1.0, 0.0, 0.0], metallic_cutoff: [0.0; 2] }
}

fn corners(mesh: &Mesh) -> Vec<Vertex> {
    let vertex = |vertex: &sf_maps::draw::Vertex| Vertex {
        position: vertex.position,
        normal: vertex.normal,
        color: vertex.color,
        uv: vertex.uv,
    };
    mesh.vertices.iter().map(vertex).collect()
}

impl Figures {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, character: &Scene) -> Self {
        surfaces.prepare(gpu, FLAT);
        surfaces.prepare(gpu, Surface { mirrored: true, ..FLAT });
        let figure = Figure::new(character);
        let head = figure.head_sprite().map(|sprite| {
            let data = &art.sprites()[sprite];
            let indices: Vec<u32> = data.mesh.parts.iter().flatten().flatten().copied().collect();
            HeadShape {
                vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&corners(&data.mesh))),
                indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)),
                index_count: indices.len() as u32,
                image: surfaces.images.group(gpu, data.image.map(|image| &art.images()[image])),
            }
        });
        Self { figure, head, plain: surfaces.images.group(gpu, None) }
    }

    pub fn pose(&self, player: &Player) -> Posed {
        let mut pose = self.figure.posed(&player.limbs);
        let held = player.weapon.and_then(|weapon| self.figure.hold(&mut pose, player.aim, weapon));
        Posed { pose, color: player.color, held }
    }

    pub fn draw(&self, gpu: &Gpu, surfaces: &Surfaces, pass: &mut wgpu::RenderPass<'_>, players: &[Posed]) {
        for Posed { pose, color, .. } in players {
            let outline = self.figure.outline(pose);
            let vertices: Vec<Vertex> = outline
                .corners
                .iter()
                .map(|corner| Vertex {
                    position: [0.0, corner.y, corner.x],
                    normal: [-1.0, 0.0, 0.0],
                    color: [255; 4],
                    uv: [0.0; 2],
                })
                .collect();
            let vertices = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&vertices));
            let indices = gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&outline.triangles));
            let place = instance(Affine3A::IDENTITY, *color);
            let place = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::bytes_of(&place));
            pass.set_pipeline(surfaces.of(FLAT));
            pass.set_bind_group(1, &self.plain, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_vertex_buffer(1, place.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..outline.triangles.len() as u32 * 3, 0, 0..1);
            if let Some((shape, world)) = self.head.as_ref().zip(self.figure.head(pose)) {
                let place = instance(world, *color);
                let place = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::bytes_of(&place));
                pass.set_bind_group(1, &shape.image, &[]);
                pass.set_vertex_buffer(0, shape.vertices.slice(..));
                pass.set_vertex_buffer(1, place.slice(..));
                pass.set_index_buffer(shape.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..shape.index_count, 0, 0..1);
            }
        }
    }
}
