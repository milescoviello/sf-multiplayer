use std::collections::{BTreeSet, HashMap};

use glam::{Affine3A, Mat3A, Vec4};
use sf_maps::draw::{Art, Scene};

use super::Gpu;
use super::forward_shader_render_loop::RuntimeNumbers;
use super::pieces::{Batch, Builder, ImageGroups, rows, sort};
use super::surfaces::{Instance, Surfaces};
use crate::place::Placed;
use crate::weapons::Model;

struct Prop {
    pieces: Vec<Instance>,
    batches: Vec<Batch>,
}

pub struct Props {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    by_model: HashMap<Model, Prop>,
    pub not_drawn: BTreeSet<String>,
}

fn place_of(instance: &Instance) -> Affine3A {
    let [x, y, z] = instance.rows.map(Vec4::from);
    let matrix = Mat3A::from_cols(x.truncate().into(), y.truncate().into(), z.truncate().into()).transpose();
    Affine3A { matrix3: matrix, translation: glam::Vec3A::new(x.w, y.w, z.w) }
}

impl Props {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, models: &[(Model, Scene)]) -> Self {
        let numbers = RuntimeNumbers::in_our_order(art);
        let mut builder = Builder::new(art, &numbers);
        let mut by_model = HashMap::new();
        for (model, scene) in models {
            let placed = Placed::of(scene);
            for drawable in &scene.drawables {
                if drawable.enabled && placed.shown[drawable.node] {
                    builder.add(drawable, placed.world[drawable.node]);
                }
            }
            let mut items = std::mem::take(&mut builder.items);
            sort(&mut items);
            let pieces = items.iter().map(|item| item.instance).collect();
            let batches = ImageGroups::of(gpu, surfaces, art, &items).batches(gpu, surfaces, &items);
            by_model.insert(*model, Prop { pieces, batches });
        }
        let Builder { shapes, not_drawn, .. } = builder;
        Self {
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&shapes.vertices)),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&shapes.indices)),
            by_model,
            not_drawn,
        }
    }

    pub fn draw(
        &self,
        gpu: &Gpu,
        surfaces: &Surfaces,
        pass: &mut wgpu::RenderPass<'_>,
        shown: impl IntoIterator<Item = (Model, Affine3A)>,
    ) {
        let shown: Vec<(&Prop, Affine3A)> =
            shown.into_iter().filter_map(|(model, world)| Some((self.by_model.get(&model)?, world))).collect();
        let instances: Vec<Instance> = shown
            .iter()
            .flat_map(|(prop, world)| {
                prop.pieces.iter().map(|piece| Instance { rows: rows(*world * place_of(piece)), ..*piece })
            })
            .collect();
        if instances.is_empty() {
            return;
        }
        let instances = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&instances));
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut first = 0;
        for (prop, _) in shown {
            for batch in &prop.batches {
                let own = first + batch.instances.start..first + batch.instances.end;
                pass.set_pipeline(surfaces.of(batch.surface));
                pass.set_bind_group(1, &batch.image, &[]);
                pass.draw_indexed(batch.part.indices.clone(), batch.part.base_vertex, own);
            }
            first += prop.pieces.len() as u32;
        }
    }
}
