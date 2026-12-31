use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{Affine3A, Mat4, Vec3};
use sf_maps::draw::{Art, Scene};
use sf_stage::{Look, Materials};

use super::forward_shader_render_loop::{RenderObjectData, RuntimeNumbers};
use super::ghosts::Ghosts;
use super::pieces::{Batch, Builder, ImageGroups, Item, rows, sort};
use super::surfaces::{Instance, Surfaces, in_a_byte};
use super::uploads::Uploaded;
use super::{Drawing, Gpu, Recording, Target};
use crate::back_ground::{BackGround, Color};
use crate::place::{BACKGROUND_AT, Placed};

pub struct Frame<'a> {
    pub clip_from_world: Mat4,
    pub background: wgpu::LoadOp<wgpu::Color>,
    pub targets: [&'a Target; 2],
}

pub struct Camera {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

struct Kept {
    data: RenderObjectData,
    node: usize,
    flip: Vec3,
    instance: Instance,
    is_background: bool,
    fades: Option<usize>,
    material_alpha: f32,
}

pub struct DrawnSoFar {
    instances: Uploaded,
    next: u32,
}

pub struct ParticleSwitch {
    pub node: usize,
    pub emits: bool,
}

pub struct Stage {
    vertices: Uploaded,
    indices: Uploaded,
    instances: Vec<Instance>,
    items: Vec<Item>,
    images: ImageGroups,
    materials: HashMap<usize, Materials>,
    texture_offsets: HashMap<usize, f32>,
    particles: Vec<(usize, usize)>,
    kept: Vec<Kept>,
    placed: Placed,
    lives_at: HashMap<usize, Affine3A>,
    slid: Vec3,
    scale_of_the_background: Vec3,
    background: BTreeMap<usize, Color>,
    batches: Vec<Batch>,
    pub not_drawn: BTreeSet<String>,
}

impl Stage {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, numbers: &RuntimeNumbers, scene: &Scene) -> Self {
        let placed = Placed::of(scene);
        let ghosts = Ghosts::of(scene, &placed);
        let mut builder = Builder::new(art, numbers);
        for drawable in scene.drawables.iter().filter(|own| own.enabled) {
            for (switched, drawable) in ghosts.looks_of(drawable) {
                let first = builder.items.len();
                builder.add(&drawable, placed.world[drawable.node]);
                builder.items[first..].iter_mut().for_each(|item| item.shown_with = switched);
            }
        }
        let Builder { shapes, items, not_drawn, .. } = builder;
        let sprites = items.iter().filter(|item| placed.is_background(item.node));
        let background = sprites.filter_map(|item| Some((item.node, item.sprite_color?))).collect();
        let mut made = Self {
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&shapes.vertices)).into(),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&shapes.indices)).into(),
            instances: vec![],
            images: ImageGroups::of(gpu, surfaces, art, &items),
            items,
            materials: HashMap::new(),
            texture_offsets: HashMap::new(),
            particles: ghosts.particles,
            kept: vec![],
            lives_at: HashMap::new(),
            slid: Vec3::ZERO,
            scale_of_the_background: Vec3::ONE,
            background,
            placed,
            batches: vec![],
            not_drawn,
        };
        made.choose_items(gpu, surfaces);
        let world = made.placed.world.clone();
        made.place(&world);
        made
    }

    fn choose_items(&mut self, gpu: &Gpu, surfaces: &mut Surfaces) {
        let materials = |ghost: usize| self.materials.get(&ghost).copied().unwrap_or_default();
        let is_shown = |item: &&Item| {
            let has_its_material =
                || item.shown_with.is_none_or(|switched| materials(switched.ghost) == switched.materials);
            self.placed.shown[item.node] && has_its_material()
        };
        let mut items: Vec<Item> = self.items.iter().filter(is_shown).cloned().collect();
        sort(&mut items);
        let kept = items.iter().map(|item| {
            let is_background = self.placed.is_background(item.node);
            Kept {
                data: item.data,
                node: item.node,
                flip: item.flip,
                instance: item.instance,
                is_background,
                fades: self
                    .background
                    .keys()
                    .position(|node| *node == item.node)
                    .filter(|_| item.sprite_color.is_some()),
                material_alpha: item.material_alpha,
            }
        });
        self.kept = kept.collect();
        self.batches = self.images.batches(gpu, surfaces, &items);
    }

    pub fn switch_materials(
        &mut self,
        gpu: &Gpu,
        surfaces: &mut Surfaces,
        looks: &HashMap<usize, Look>,
    ) -> Vec<ParticleSwitch> {
        self.texture_offsets = looks.iter().filter_map(|(node, look)| Some((*node, look.texture_offset?))).collect();
        let materials: HashMap<usize, Materials> = looks
            .iter()
            .map(|(node, look)| (*node, look.materials))
            .filter(|(_, materials)| *materials != Materials::Own)
            .collect();
        if materials == self.materials {
            return vec![];
        }
        self.materials = materials;
        self.choose_items(gpu, surfaces);
        let emits = |ghost: &usize| self.materials.get(ghost) != Some(&Materials::Off);
        self.particles.iter().map(|(node, ghost)| ParticleSwitch { node: *node, emits: emits(ghost) }).collect()
    }

    pub fn switch_nodes(&mut self, gpu: &Gpu, surfaces: &mut Surfaces, switched: &HashMap<usize, bool>) {
        let shown = self.placed.shown_with(switched);
        if shown != self.placed.shown {
            self.placed.shown = shown;
            self.choose_items(gpu, surfaces);
        }
    }

    pub fn is_under(&self, node: usize, above: usize) -> bool {
        self.placed.with_what_is_above([node]).contains(&above)
    }

    pub fn shown(&self) -> &[bool] {
        &self.placed.shown
    }

    pub fn place_nodes(&mut self, places: HashMap<usize, Affine3A>) -> Vec<Affine3A> {
        self.lives_at = places;
        let world = self.placed.with(&self.lives_at);
        self.place(&world);
        world
    }

    pub fn sprites_of_the_background(&self) -> Vec<Color> {
        self.background.values().copied().collect()
    }

    pub fn slide(&mut self, by: Vec3, background: &BackGround) {
        let scale = Vec3::from_array(background.local_scale.to_array());
        if self.slid != by || self.scale_of_the_background != scale || !self.background.values().eq(&background.sprites)
        {
            (self.slid, self.scale_of_the_background) = (by, scale);
            self.background.values_mut().zip(&background.sprites).for_each(|(own, color)| *own = *color);
            let world = self.placed.with(&self.lives_at);
            self.place(&world);
        }
    }

    fn place(&mut self, world: &[Affine3A]) {
        let background = self.sprites_of_the_background();
        let slid = Affine3A::from_translation(self.slid);
        let grown = Affine3A::from_translation(BACKGROUND_AT)
            * Affine3A::from_scale(self.scale_of_the_background)
            * Affine3A::from_translation(-BACKGROUND_AT);
        for kept in &mut self.kept {
            let moved = if kept.is_background { grown } else { slid };
            let place = moved * world[kept.node] * Affine3A::from_scale(kept.flip);
            kept.instance.rows = rows(place);
            if let Some(offset) = self.texture_offsets.get(&kept.node) {
                kept.instance.uv_scale_offset[2..].copy_from_slice(&[*offset, 0.0]);
            }
            if let Some(sprite) = kept.fades {
                kept.instance.color[3] = kept.material_alpha * in_a_byte(background[sprite][3]);
            }
        }
        self.instances.clear();
        self.instances.extend(self.kept.iter().map(|kept| kept.instance));
    }

    pub fn begin(&self, drawing: &mut Drawing<'_>) -> DrawnSoFar {
        DrawnSoFar { instances: drawing.upload(&self.instances), next: 0 }
    }

    pub fn draw_what_comes_before(&self, other: &RenderObjectData, drawing: &mut Drawing<'_>, so_far: &mut DrawnSoFar) {
        let end = self.kept.partition_point(|kept| kept.data.in_the_order_of_drawing(other).is_le()) as u32;
        self.draw_until(end, drawing, so_far);
    }

    pub fn draw_the_rest(&self, drawing: &mut Drawing<'_>, so_far: &mut DrawnSoFar) {
        self.draw_until(self.kept.len() as u32, drawing, so_far);
    }

    fn draw_until(&self, end: u32, drawing: &mut Drawing<'_>, DrawnSoFar { instances: places, next }: &mut DrawnSoFar) {
        if end <= *next {
            return;
        }
        let meant = std::mem::replace(next, end)..end;
        let Drawing { surfaces, pass, .. } = drawing;
        pass.set_vertex_buffer(0, self.vertices.slice());
        pass.set_vertex_buffer(1, places.slice());
        pass.set_index_buffer(self.indices.slice(), wgpu::IndexFormat::Uint32);
        let first = self.batches.partition_point(|batch| batch.instances.end <= meant.start);
        for batch in self.batches[first..].iter().take_while(|batch| batch.instances.start < meant.end) {
            let instances = batch.instances.start.max(meant.start)..batch.instances.end.min(meant.end);
            pass.set_pipeline(surfaces.of(batch.surface));
            pass.set_bind_group(1, &batch.image, &[]);
            pass.draw_indexed(batch.part.indices.clone(), batch.part.base_vertex, instances);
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
        (gpu, surfaces): (&'a Gpu, &'a Surfaces),
        Frame { clip_from_world, background, targets: [color, depth] }: Frame<'_>,
        Recording { encoder, uploads }: &'a mut Recording,
    ) -> Drawing<'a> {
        uploads.change(&self.buffer, bytemuck::bytes_of(&clip_from_world.to_cols_array()));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: background, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth.view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_bind_group(0, &self.group, &[]);
        Drawing { gpu, surfaces, uploads, pass }
    }
}
