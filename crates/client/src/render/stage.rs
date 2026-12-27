use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use glam::{Affine3A, Mat4, Vec3};
use sf_maps::draw::{Art, Drawable, Look, Material, Mesh, Scene};

use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};
use super::{Gpu, view_of};
use crate::place::{Moved, Placed};

const LAST_OPAQUE_QUEUE: u32 = 2500;

#[derive(Clone, PartialEq)]
struct Part {
    indices: Range<u32>,
    base_vertex: i32,
}

struct Shape {
    flip: Vec3,
    part: Part,
    center: Vec3,
    tint: [f32; 4],
    image: Option<usize>,
}

struct Item {
    node: usize,
    flip: Vec3,
    surface: Surface,
    image: Option<usize>,
    part: Part,
    instance: Instance,
    queue: u32,
    layer: (i16, i16),
    distance: f32,
}

struct Batch {
    surface: Surface,
    image: wgpu::BindGroup,
    part: Part,
    instances: Range<u32>,
}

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

#[derive(Default)]
struct Shapes {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

pub(super) struct Paint {
    pub shading: Shading,
    pub queue: u32,
    pub image: Option<usize>,
    pub color: [f32; 4],
    pub emission: [f32; 4],
    pub uv_scale_offset: [f32; 4],
    pub metallic_cutoff: [f32; 2],
}

const WHITE: [f32; 4] = [1.0; 4];

impl Shapes {
    fn add(&mut self, mesh: &Mesh) -> Vec<Part> {
        let base = self.vertices.len() as i32;
        self.vertices.extend(mesh.vertices.iter().map(|vertex| Vertex {
            position: vertex.position,
            normal: vertex.normal,
            color: vertex.color,
            uv: vertex.uv,
        }));
        let mut parts = Vec::with_capacity(mesh.parts.len());
        for part in &mesh.parts {
            let first = self.indices.len() as u32;
            self.indices.extend(part.iter().flatten());
            parts.push(Part { indices: first..self.indices.len() as u32, base_vertex: base });
        }
        parts
    }
}

pub(super) fn paint(material: &Material) -> Result<Paint, String> {
    let shading = match (material.shader.as_str(), material.number("_Mode").unwrap_or_default() as u32) {
        ("Unlit/Color", _) => Shading::Unlit,
        ("Sprites/Default", _) => Shading::Sprite,
        ("Standard", 0 | 1) => Shading::Standard,
        ("Standard", 2) => Shading::StandardFade,
        ("Standard", 3) => Shading::StandardTransparent,
        ("Particles/Alpha Blended", _) => Shading::ParticleBlended,
        ("Particles/Additive", _) => Shading::ParticleAdditive,
        ("Particles/Additive (Soft)", _) => Shading::ParticleSoftAdditive,
        ("Particles/Alpha Blended Premultiply", _) => Shading::ParticlePremultiplied,
        (other, _) => return Err(other.to_owned()),
    };
    let standard = material.shader == "Standard";
    let usual_queue = match shading {
        Shading::Unlit | Shading::Standard => 2000,
        _ => 3000,
    };
    let image = material.image("_MainTex");
    let [scale, offset] = image.map_or([[1.0; 2], [0.0; 2]], |image| [image.scale, image.offset]);
    let glows = standard && material.has_keyword("_EMISSION");
    let cuts = standard && material.has_keyword("_ALPHATEST_ON");
    Ok(Paint {
        shading,
        queue: material.queue.unwrap_or(usual_queue),
        image: image.map(|image| image.image),
        color: material.color("_Color").unwrap_or(WHITE),
        emission: match material.shader.as_str() {
            "Particles/Alpha Blended" | "Particles/Additive" => material.color("_TintColor").unwrap_or([0.5; 4]),
            _ if glows => material.color("_EmissionColor").unwrap_or_default(),
            _ => [0.0; 4],
        },
        uv_scale_offset: [scale[0], scale[1], offset[0], offset[1]],
        metallic_cutoff: [
            material.number("_Metallic").unwrap_or_default(),
            if cuts { material.number("_Cutoff").unwrap_or_default() } else { 0.0 },
        ],
    })
}

fn rows(world: Affine3A) -> [[f32; 4]; 3] {
    let rows = Mat4::from(world).transpose();
    [rows.x_axis.into(), rows.y_axis.into(), rows.z_axis.into()]
}

fn center(mesh: &Mesh) -> Vec3 {
    let points = || mesh.vertices.iter().map(|vertex| Vec3::from(vertex.position));
    let low = points().fold(Vec3::INFINITY, Vec3::min);
    let high = points().fold(Vec3::NEG_INFINITY, Vec3::max);
    if low.is_finite() { (low + high) / 2.0 } else { Vec3::ZERO }
}

struct Builder<'a> {
    art: &'a Art,
    shapes: Shapes,
    meshes: Vec<Option<Vec<Part>>>,
    sprites: Vec<Option<Vec<Part>>>,
    items: Vec<Item>,
    not_drawn: BTreeSet<String>,
}

impl<'a> Builder<'a> {
    fn new(art: &'a Art) -> Self {
        Self {
            art,
            shapes: Shapes::default(),
            meshes: vec![None; art.meshes().len()],
            sprites: vec![None; art.sprites().len()],
            items: Vec::new(),
            not_drawn: BTreeSet::new(),
        }
    }

    fn add(&mut self, drawable: &Drawable, world: Affine3A) {
        let art = self.art;
        match &drawable.look {
            Look::Mesh(Some(mesh)) => {
                let geometry = &art.meshes()[*mesh];
                let shapes = &mut self.shapes;
                let parts = self.meshes[*mesh].get_or_insert_with(|| shapes.add(geometry)).clone();
                let center = center(geometry);
                for (index, material) in drawable.materials.iter().enumerate() {
                    if let Some(part) = parts.get(index).or(parts.last()).cloned() {
                        self.push(
                            drawable,
                            *material,
                            world,
                            Shape { flip: Vec3::ONE, part, center, tint: WHITE, image: None },
                        );
                    }
                }
            }
            Look::Sprite(look) => {
                let Some(sprite) = look.sprite else { return };
                if look.sliced || look.tiled {
                    self.not_drawn.insert("a sliced or tiled sprite".to_owned());
                }
                let sprite_data = &art.sprites()[sprite];
                let shapes = &mut self.shapes;
                let parts = self.sprites[sprite].get_or_insert_with(|| shapes.add(&sprite_data.mesh)).clone();
                let side = |flipped: bool| if flipped { -1.0 } else { 1.0 };
                let flip = Vec3::new(side(look.flip[0]), side(look.flip[1]), 1.0);
                let material = drawable.materials.first().copied().flatten();
                let center = center(&sprite_data.mesh);
                for part in parts {
                    let shape = Shape { flip, part, center, tint: look.color, image: sprite_data.image };
                    self.push(drawable, material, world, shape);
                }
            }
            Look::Mesh(None) => {}
        }
    }

    fn push(&mut self, drawable: &Drawable, material: Option<usize>, world: Affine3A, shape: Shape) {
        let Some(material) = material else {
            self.not_drawn.insert("a renderer without a material".to_owned());
            return;
        };
        let paint = match paint(&self.art.materials()[material]) {
            Ok(paint) => paint,
            Err(shader) => {
                self.not_drawn.insert(shader);
                return;
            }
        };
        let world = world * Affine3A::from_scale(shape.flip);
        let tinted = paint.shading == Shading::Sprite;
        let color = std::array::from_fn(|part| paint.color[part] * if tinted { shape.tint[part] } else { 1.0 });
        self.items.push(Item {
            node: drawable.node,
            flip: shape.flip,
            surface: Surface { shading: paint.shading, mirrored: world.matrix3.determinant() < 0.0 },
            image: shape.image.or(paint.image),
            part: shape.part,
            instance: Instance {
                rows: rows(world),
                color,
                emission: paint.emission,
                uv_scale_offset: paint.uv_scale_offset,
                metallic_cutoff: paint.metallic_cutoff,
            },
            queue: paint.queue,
            layer: (drawable.layer, drawable.order),
            distance: world.transform_point3(shape.center).x,
        });
    }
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
        items.sort_by(|a, b| {
            let see_through = |item: &Item| item.queue > LAST_OPAQUE_QUEUE;
            see_through(a).cmp(&see_through(b)).then(a.layer.cmp(&b.layer)).then(a.queue.cmp(&b.queue)).then(
                if see_through(a) { b.distance.total_cmp(&a.distance) } else { a.distance.total_cmp(&b.distance) },
            )
        });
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

    pub fn move_objects(&mut self, gpu: &Gpu, objects: impl IntoIterator<Item = (u16, Moved)>) {
        let known = objects.into_iter().filter_map(|(index, moved)| Some((*self.by_network_index.get(&index)?, moved)));
        self.moved.extend(known);
        let world = self.placed.with(&self.moved);
        for (node, flip, instance) in &mut self.kept {
            instance.rows = rows(world[*node] * Affine3A::from_scale(*flip));
        }
        let instances: Vec<Instance> = self.kept.iter().map(|kept| kept.2).collect();
        gpu.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&instances));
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

fn batches(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, items: Vec<Item>) -> Vec<Batch> {
    let mut groups: Vec<Option<wgpu::BindGroup>> = vec![None; art.images().len() + 1];
    let mut batches: Vec<Batch> = Vec::new();
    let mut last_image = None;
    for (index, item) in items.into_iter().enumerate() {
        let index = index as u32;
        if let Some(batch) = batches.last_mut()
            && (batch.surface, last_image, &batch.part) == (item.surface, Some(item.image), &item.part)
        {
            batch.instances.end = index + 1;
            continue;
        }
        surfaces.prepare(gpu, item.surface);
        let place = item.image.map_or(0, |image| image + 1);
        let image = groups[place]
            .get_or_insert_with(|| surfaces.images.group(gpu, item.image.map(|image| &art.images()[image])))
            .clone();
        last_image = Some(item.image);
        batches.push(Batch { surface: item.surface, image, part: item.part, instances: index..index + 1 });
    }
    batches
}
