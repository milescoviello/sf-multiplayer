use std::collections::{BTreeSet, HashMap};

use glam::{Affine3A, Mat4, Vec3};
use sf_maps::draw::{Art, Scene};

use super::pieces::{Batch, Builder, batches, rows, sort};
use super::surfaces::{Instance, Surfaces};
use super::{Gpu, view_of};
use crate::place::{Moved, Placed};

pub struct Frame<'a> {
    pub clip_from_world: Mat4,
    pub background: wgpu::Color,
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
    by_network_index: HashMap<u16, usize>,
    moved: HashMap<usize, Moved>,
    slid: Vec3,
    background: f32,
    batches: Vec<Batch>,
    pub not_drawn: BTreeSet<String>,
}

impl Stage {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, scene: &Scene) -> Self {
        let placed = Placed::of(scene);
        let mut builder = Builder::new(art);
        for drawable in &scene.drawables {
            if drawable.enabled && placed.shown[drawable.node] {
                builder.add(drawable, placed.world[drawable.node]);
            }
        }
        let Builder { shapes, mut items, not_drawn, .. } = builder;
        sort(&mut items);
        let instances: Vec<Instance> = items.iter().map(|item| item.instance).collect();
        let numbered = scene.nodes.iter().enumerate().filter_map(|(node, data)| Some((data.network_index?, node)));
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
            by_network_index: numbered.collect(),
            moved: HashMap::new(),
            slid: Vec3::ZERO,
            background: 1.0,
            placed,
            batches: batches(gpu, surfaces, art, items),
            not_drawn,
        }
    }

    pub fn move_objects(&mut self, gpu: &Gpu, objects: impl IntoIterator<Item = (u16, Moved)>) -> Vec<Affine3A> {
        let known = objects.into_iter().filter_map(|(index, moved)| Some((*self.by_network_index.get(&index)?, moved)));
        self.moved.extend(known);
        let world = self.placed.with(&self.moved);
        self.place(gpu, &world);
        world
    }

    pub fn slide(&mut self, gpu: &Gpu, by: Vec3, background: f32) {
        if (self.slid, self.background) != (by, background) {
            (self.slid, self.background) = (by, background);
            let world = self.placed.with(&self.moved);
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
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(background), store: wgpu::StoreOp::Store },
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
