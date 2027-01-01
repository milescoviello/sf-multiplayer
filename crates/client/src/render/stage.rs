use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{Affine3A, Mat4, Vec3};
use sf_maps::draw::{Art, Drawable, Look as Shape, Scene, SpriteLook};
use sf_physics::unity::{Local, Object};
use sf_stage::{Look, Materials};

use super::forward_shader_render_loop::{PictureOfAMap, RenderObjectData, RuntimeNumbers};
use super::ghosts::Ghosts;
use super::pieces::{Batch, Builder, ImageGroups, Item, are_in_order, sort};
use super::surfaces::{Instance, Surfaces, in_a_byte};
use super::uploads::Uploaded;
use super::{Drawing, Gpu, Recording, Target};
use crate::back_ground::{BackGround, Color};
use crate::place::Placed;
use crate::view::EYE_AT_REST;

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
    item: Item,
    is_background: bool,
    fades: Option<usize>,
}

impl AsRef<Item> for Kept {
    fn as_ref(&self) -> &Item {
        &self.item
    }
}

impl AsMut<Item> for Kept {
    fn as_mut(&mut self) -> &mut Item {
        &mut self.item
    }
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
    other_sprites: BTreeMap<usize, Vec<Option<usize>>>,
    own_sprites: HashMap<usize, usize>,
    swapped: HashMap<usize, usize>,
    texture_offsets: HashMap<usize, f32>,
    particles: Vec<(usize, usize)>,
    kept: Vec<Kept>,
    placed: Placed,
    lives_at: HashMap<usize, Object>,
    slid: Vec3,
    eye: f32,
    places_by_picture: HashMap<PictureOfAMap, HashMap<usize, i32>>,
    ranks: Vec<i32>,
    end_of_the_list: i32,
    backgrounds: BTreeMap<(usize, usize), Color>,
    batches: Vec<Batch>,
    pub not_drawn: BTreeSet<String>,
}

fn sprite_of(drawable: &Drawable) -> Option<usize> {
    match &drawable.look {
        Shape::Sprite(look) => look.sprite,
        Shape::Mesh(_) => None,
    }
}

fn with_other_sprites(drawable: &Drawable, others: &BTreeMap<usize, Vec<Option<usize>>>) -> Vec<Drawable> {
    let (Shape::Sprite(look), Some(others)) = (&drawable.look, others.get(&drawable.node)) else {
        return vec![drawable.clone()];
    };
    let sprites: BTreeSet<usize> = others.iter().copied().chain([look.sprite]).flatten().collect();
    let with = |sprite| Shape::Sprite(SpriteLook { sprite: Some(sprite), ..look.clone() });
    sprites.into_iter().map(|sprite| Drawable { look: with(sprite), ..drawable.clone() }).collect()
}

impl Stage {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, numbers: &RuntimeNumbers, scene: &Scene) -> Self {
        let placed = Placed::of(scene);
        let ghosts = Ghosts::of(scene, &placed);
        let mut builder = Builder::new(art, numbers);
        let enabled = scene.drawables.iter().filter(|own| own.enabled);
        for drawable in enabled.clone().flat_map(|drawable| with_other_sprites(drawable, &scene.other_sprites)) {
            let swapped_to = sprite_of(&drawable).filter(|_| scene.other_sprites.contains_key(&drawable.node));
            for (switched, drawable) in ghosts.looks_of(&drawable) {
                let first = builder.items.len();
                builder.add(&drawable, placed.world[drawable.node]);
                for item in &mut builder.items[first..] {
                    (item.shown_with, item.swapped_to) = (switched, swapped_to);
                }
            }
        }
        let sprites = enabled.filter_map(|own| Some((own.node, sprite_of(own)?)));
        let own_sprites: HashMap<_, _> = sprites.filter(|(node, _)| scene.other_sprites.contains_key(node)).collect();
        let Builder { shapes, items, not_drawn, .. } = builder;
        let sprite = |item: &Item| Some(((placed.background_of(item.node)?, item.node), item.sprite_color?));
        let backgrounds = items.iter().filter_map(sprite).collect();
        for item in &items {
            surfaces.prepare(gpu, item.surface);
        }
        let mut made = Self {
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&shapes.vertices)).into(),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&shapes.indices)).into(),
            instances: vec![],
            images: ImageGroups::of(gpu, surfaces, art, &items),
            items,
            materials: HashMap::new(),
            other_sprites: scene.other_sprites.clone(),
            swapped: own_sprites.clone(),
            own_sprites,
            texture_offsets: HashMap::new(),
            particles: ghosts.particles,
            kept: vec![],
            lives_at: HashMap::new(),
            slid: Vec3::ZERO,
            eye: EYE_AT_REST.x,
            places_by_picture: numbers.places_by_picture.clone(),
            ranks: placed.ranks_children_first(),
            end_of_the_list: numbers.places_in_the_list.values().max().map_or(0, |last| last + 1),
            backgrounds,
            placed,
            batches: vec![],
            not_drawn,
        };
        made.choose_items();
        let world = made.placed.world.clone();
        made.place(&world);
        made
    }

    fn choose_items(&mut self) {
        let materials = |ghost: usize| self.materials.get(&ghost).copied().unwrap_or_default();
        let is_shown = |item: &&Item| {
            let has_its_material =
                || item.shown_with.is_none_or(|switched| materials(switched.ghost) == switched.materials);
            let has_its_sprite = || item.swapped_to.is_none_or(|sprite| self.swapped.get(&item.node) == Some(&sprite));
            self.placed.shown[item.node] && has_its_material() && has_its_sprite()
        };
        let sprite = |own: &Item| self.backgrounds.keys().position(|(_, node)| *node == own.node);
        let kept = self.items.iter().filter(is_shown).map(|item| Kept {
            item: item.clone(),
            is_background: self.placed.is_background(item.node),
            fades: sprite(item).filter(|_| item.sprite_color.is_some()),
        });
        self.kept = kept.collect();
        self.put_in_order();
    }

    fn put_in_order(&mut self) {
        sort(&mut self.kept, self.eye);
        self.batches = self.images.batches(self.kept.iter().map(|kept| &kept.item));
    }

    pub fn switch_materials(&mut self, looks: &HashMap<usize, Look>) -> Vec<ParticleSwitch> {
        self.texture_offsets = looks.iter().filter_map(|(node, look)| Some((*node, look.texture_offset?))).collect();
        let materials: HashMap<usize, Materials> = looks
            .iter()
            .map(|(node, look)| (*node, look.materials))
            .filter(|(_, materials)| *materials != Materials::Own)
            .collect();
        let sprite = |node: usize, index: usize| self.other_sprites.get(&node)?.get(index).copied().flatten();
        let mut swapped = self.own_sprites.clone();
        swapped.extend(looks.iter().filter_map(|(node, look)| Some((*node, sprite(*node, look.sprite?)?))));
        if materials == self.materials && swapped == self.swapped {
            return vec![];
        }
        (self.materials, self.swapped) = (materials, swapped);
        self.choose_items();
        let emits = |ghost: &usize| self.materials.get(ghost) != Some(&Materials::Off);
        self.particles.iter().map(|(node, ghost)| ParticleSwitch { node: *node, emits: emits(ghost) }).collect()
    }

    pub fn switch_nodes(&mut self, switched: &HashMap<usize, bool>) {
        let shown = self.placed.shown_with(switched);
        if shown != self.placed.shown {
            let before = std::mem::replace(&mut self.placed.shown, shown.clone());
            self.put_at_the_end_of_the_list(|node| shown[node] && !before[node]);
            self.choose_items();
        }
    }

    pub fn come_on(&mut self) {
        self.put_at_the_end_of_the_list(|_| true);
        self.choose_items();
    }

    fn put_at_the_end_of_the_list(&mut self, comes_on: impl Fn(usize) -> bool) {
        let end = self.end_of_the_list;
        for item in self.items.iter_mut().filter(|item| comes_on(item.node)) {
            item.data.place_in_the_list = end + self.ranks[item.node];
            self.end_of_the_list = end + self.ranks.len() as i32;
        }
    }

    pub fn with_all_above(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        self.placed.with_all_above(node)
    }

    pub fn is_under(&self, node: usize, above: usize) -> bool {
        self.with_all_above(node).any(|node| node == above)
    }

    pub fn shown(&self) -> &[bool] {
        &self.placed.shown
    }

    pub fn place_nodes(&mut self, places: HashMap<usize, Object>, animated: HashMap<usize, Local>) -> Vec<Affine3A> {
        (self.lives_at, self.placed.background.moved) = (places, animated);
        let world = self.placed.with(&self.lives_at);
        self.place(&world);
        world
    }

    pub fn sprites_of_each_background(&self) -> Vec<Vec<Color>> {
        let sprites: Vec<_> = self.backgrounds.iter().collect();
        let each = sprites.chunk_by(|((one, _), _), ((other, _), _)| one == other);
        each.map(|sprites| sprites.iter().map(|(_, color)| **color).collect()).collect()
    }

    pub fn slide(&mut self, by: Vec3, backgrounds: &[BackGround]) {
        let scale = backgrounds.first().map_or(1.0, |own| own.local_scale.x);
        let sprites = || backgrounds.iter().flat_map(|own| &own.sprites);
        let has_grown = self.placed.background.scale.to_bits() != scale.to_bits();
        if self.slid != by || has_grown || !self.backgrounds.values().eq(sprites()) {
            (self.slid, self.placed.background.scale) = (by, scale);
            self.backgrounds.values_mut().zip(sprites()).for_each(|(own, color)| *own = *color);
            let world = self.placed.with(&self.lives_at);
            self.place(&world);
        }
    }

    fn place(&mut self, world: &[Affine3A]) {
        let sprites: Vec<Color> = self.backgrounds.values().copied().collect();
        let slid = Affine3A::from_translation(self.slid);
        for Kept { item, is_background, fades } in &mut self.kept {
            let place = if *is_background { world[item.node] } else { slid * world[item.node] };
            item.put_at(place);
            if let Some(offset) = self.texture_offsets.get(&item.node) {
                item.instance.uv_scale_offset[2..].copy_from_slice(&[*offset, 0.0]);
            }
            if let Some(sprite) = *fades {
                item.instance.color[3] = item.material_alpha * in_a_byte(sprites[sprite][3]);
            }
        }
        self.keep_in_order();
    }

    pub fn draw_in_the_order_of_picture(&mut self, picture: PictureOfAMap) {
        let Some(places) = self.places_by_picture.get(&picture) else { return };
        for item in self.items.iter_mut().chain(self.kept.iter_mut().map(|kept| &mut kept.item)) {
            item.data.place_in_the_list = places.get(&item.node).copied().unwrap_or_default();
        }
        self.keep_in_order();
    }

    pub fn look_from(&mut self, eye: f32) {
        if self.eye.to_bits() != eye.to_bits() {
            self.eye = eye;
            self.keep_in_order();
        }
    }

    fn keep_in_order(&mut self) {
        if !are_in_order(&self.kept, self.eye) {
            self.put_in_order();
        }
        self.instances.clear();
        self.instances.extend(self.kept.iter().map(|kept| kept.item.instance));
    }

    pub fn begin(&self, drawing: &mut Drawing<'_>) -> DrawnSoFar {
        DrawnSoFar { instances: drawing.upload(&self.instances), next: 0 }
    }

    pub fn draw_what_comes_before(&self, other: &RenderObjectData, drawing: &mut Drawing<'_>, so_far: &mut DrawnSoFar) {
        let end =
            self.kept.partition_point(|kept| kept.item.data.in_the_order_of_drawing(other, self.eye).is_le()) as u32;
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
