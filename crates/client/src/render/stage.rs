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

pub struct Stage {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    kept: Vec<(usize, Vec3, Instance)>,
    placed: Placed,
    by_network_index: HashMap<u16, usize>,
    moved: HashMap<usize, Moved>,
    camera: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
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
        let camera = gpu.buffer(wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&Mat4::IDENTITY.to_cols_array()));
        Self {
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&shapes.vertices)),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&shapes.indices)),
            instances: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&instances)),
            kept: items.iter().map(|item| (item.node, item.flip, item.instance)).collect(),
            by_network_index: numbered.collect(),
            moved: HashMap::new(),
            placed,
            camera_group: surfaces.camera(gpu, &camera),
            camera,
            batches: batches(gpu, surfaces, art, items),
            not_drawn,
        }
    }

    pub fn move_objects(&mut self, gpu: &Gpu, objects: impl IntoIterator<Item = (u16, Moved)>) -> Vec<Affine3A> {
        let known = objects.into_iter().filter_map(|(index, moved)| Some((*self.by_network_index.get(&index)?, moved)));
        self.moved.extend(known);
        let world = self.placed.with(&self.moved);
        for (node, flip, instance) in &mut self.kept {
            instance.rows = rows(world[*node] * Affine3A::from_scale(*flip));
        }
        let instances: Vec<Instance> = self.kept.iter().map(|kept| kept.2).collect();
        gpu.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&instances));
        world
    }

    pub fn draw(
        &self,
        gpu: &Gpu,
        surfaces: &Surfaces,
        Frame { clip_from_world, background, targets: [color, depth] }: Frame<'_>,
        encoder: &mut wgpu::CommandEncoder,
        extra: impl FnOnce(&mut wgpu::RenderPass<'_>),
    ) {
        gpu.queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&clip_from_world.to_cols_array()));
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
        pass.set_bind_group(0, &self.camera_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for batch in &self.batches {
            pass.set_pipeline(surfaces.of(batch.surface));
            pass.set_bind_group(1, &batch.image, &[]);
            pass.draw_indexed(batch.part.indices.clone(), batch.part.base_vertex, batch.instances.clone());
        }
        extra(&mut pass);
    }
}
