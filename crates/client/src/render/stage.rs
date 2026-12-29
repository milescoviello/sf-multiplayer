use std::collections::{BTreeSet, HashMap};

use glam::{Affine3A, Mat4, Vec3};
use sf_maps::draw::{Art, Scene};

use super::forward_shader_render_loop::RuntimeNumbers;
use super::pieces::{Batch, Builder, batches, rows, sort};
use super::surfaces::{Instance, Surfaces};
use super::{Gpu, view_of};
use crate::place::Placed;

pub struct Frame<'a> {
    pub clip_from_world: Mat4,
    pub background: wgpu::LoadOp<wgpu::Color>,
    pub targets: [&'a wgpu::Texture; 2],
}

pub struct Camera {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

struct Kept {
    node: usize,
    flip: Vec3,
    instance: Instance,
    is_background: bool,
    alpha: f32,
}

pub struct Stage {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    kept: Vec<Kept>,
    placed: Placed,
    lives_at: HashMap<usize, Affine3A>,
    slid: Vec3,
    background: f32,
    batches: Vec<Batch>,
    pub not_drawn: BTreeSet<String>,
}

impl Stage {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, numbers: &RuntimeNumbers, scene: &Scene) -> Self {
        let placed = Placed::of(scene);
        let mut builder = Builder::new(art, numbers);
        for drawable in &scene.drawables {
            if drawable.enabled && placed.shown[drawable.node] {
                builder.add(drawable, placed.world[drawable.node]);
            }
        }
        let Builder { shapes, mut items, not_drawn, .. } = builder;
        sort(&mut items);
        let instances: Vec<Instance> = items.iter().map(|item| item.instance).collect();
        Self {
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&shapes.vertices)),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&shapes.indices)),
            instances: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&instances)),
            kept: items
                .iter()
                .map(|item| Kept {
                    node: item.node,
                    flip: item.flip,
                    instance: item.instance,
                    is_background: placed.is_background(item.node),
                    alpha: item.instance.color[3],
                })
                .collect(),
            lives_at: HashMap::new(),
            slid: Vec3::ZERO,
            background: 1.0,
            placed,
            batches: batches(gpu, surfaces, art, items),
            not_drawn,
        }
    }

    pub fn place_nodes(&mut self, gpu: &Gpu, places: HashMap<usize, Affine3A>) -> Vec<Affine3A> {
        self.lives_at = places;
        let world = self.placed.with(&self.lives_at);
        self.place(gpu, &world);
        world
    }

    pub fn slide(&mut self, gpu: &Gpu, by: Vec3, background: f32) {
        if (self.slid, self.background) != (by, background) {
            (self.slid, self.background) = (by, background);
            let world = self.placed.with(&self.lives_at);
            self.place(gpu, &world);
        }
    }

    fn place(&mut self, gpu: &Gpu, world: &[Affine3A]) {
        for kept in &mut self.kept {
            let slid = if kept.is_background { Vec3::ZERO } else { self.slid };
            let place = Affine3A::from_translation(slid) * world[kept.node] * Affine3A::from_scale(kept.flip);
            kept.instance.rows = rows(place);
            kept.instance.color[3] = kept.alpha * if kept.is_background { self.background } else { 1.0 };
        }
        let instances: Vec<Instance> = self.kept.iter().map(|kept| kept.instance).collect();
        gpu.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&instances));
    }

    pub fn draw(&self, surfaces: &Surfaces, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for batch in &self.batches {
            pass.set_pipeline(surfaces.of(batch.surface));
            pass.set_bind_group(1, &batch.image, &[]);
            pass.draw_indexed(batch.part.indices.clone(), batch.part.base_vertex, batch.instances.clone());
        }
    }
}

impl Camera {
    pub fn new(gpu: &Gpu, surfaces: &Surfaces) -> Self {
        let buffer = gpu.buffer(wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&Mat4::IDENTITY.to_cols_array()));
        Self { group: surfaces.camera(gpu, &buffer), buffer }
    }

    pub fn begin<'a>(
        &self,
        gpu: &Gpu,
        Frame { clip_from_world, background, targets: [color, depth] }: Frame<'_>,
        encoder: &'a mut wgpu::CommandEncoder,
    ) -> wgpu::RenderPass<'a> {
        gpu.queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&clip_from_world.to_cols_array()));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view_of(color),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: background, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view_of(depth),
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass
    }
}
