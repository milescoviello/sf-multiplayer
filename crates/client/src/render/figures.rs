use glam::{Affine3A, Mat4, Vec3};
use sf_maps::draw::{Art, Mesh, Scene};

use super::Gpu;
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex, in_a_byte};
use crate::fight::Limbs;
use crate::figure::Figure;

const FLAT: Surface = Surface { shading: Shading::Sprite, mirrored: false };

pub struct Player {
    pub limbs: Limbs,
    pub head: Vec3,
    pub color: [f32; 4],
    pub is_hurt: bool,
}

pub struct Posed {
    pose: Vec<Affine3A>,
    head: Vec3,
    line_color: [f32; 4],
    head_color: [f32; 4],
}

struct HeadShape {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    image: wgpu::BindGroup,
}

pub struct Figures {
    figure: Figure,
    hurt_line_color: Option<[f32; 4]>,
    head: Option<HeadShape>,
    plain: wgpu::BindGroup,
}

fn instance(world: Affine3A, color: [f32; 4]) -> Instance {
    let rows = Mat4::from(world).transpose();
    let rows = [rows.x_axis.into(), rows.y_axis.into(), rows.z_axis.into()];
    Instance {
        rows,
        color,
        emission: [0.0; 4],
        uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
        metallic_cutoff: [0.0; 2],
        is_batched: 0,
    }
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
        let hurt_line_color = figure.hurt_material().and_then(|material| art.materials()[material].color("_Color"));
        Self { figure, hurt_line_color, head, plain: surfaces.images.group(gpu, None) }
    }

    pub fn pose(&self, player: &Player) -> Posed {
        const HURT_HEAD_COLOR: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
        let Player { limbs, head, color, is_hurt } = player;
        Posed {
            pose: self.figure.posed(limbs),
            head: *head,
            line_color: self.hurt_line_color.filter(|_| *is_hurt).unwrap_or(*color),
            head_color: if *is_hurt { HURT_HEAD_COLOR } else { color.map(in_a_byte) },
        }
    }

    pub fn draw(&self, gpu: &Gpu, surfaces: &Surfaces, pass: &mut wgpu::RenderPass<'_>, players: &[Posed]) {
        for Posed { pose, head, line_color, head_color } in players {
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
            let place = instance(Affine3A::IDENTITY, *line_color);
            let place = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::bytes_of(&place));
            pass.set_pipeline(surfaces.of(FLAT));
            pass.set_bind_group(1, &self.plain, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_vertex_buffer(1, place.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..outline.triangles.len() as u32 * 3, 0, 0..1);
            if let Some((shape, world)) = self.head.as_ref().zip(self.figure.head(pose, *head)) {
                let place = instance(world, *head_color);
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
