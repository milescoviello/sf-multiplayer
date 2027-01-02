use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use glam::{Affine3A, Mat4, Vec3};
use sf_maps::draw::{Art, Drawable, Look, Material, Mesh};
use sf_stage::Materials;

use super::Gpu;
use super::forward_shader_render_loop::{RenderObjectData, RuntimeNumbers, sprite_properties_hash};
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};
use crate::back_ground::Color;
use crate::view::distance_from_the_origin;

const MOST_BATCHED_VERTICES: usize = 300;
const BATCHED: u32 = 2;

#[derive(Clone, PartialEq)]
pub struct Part {
    pub indices: Range<u32>,
    pub base_vertex: i32,
}

struct Shape {
    flip: Vec3,
    part: Part,
    center: Vec3,
    tint: [f32; 4],
    sprite_color: Option<Color>,
    image: Option<usize>,
    material_index: usize,
    mesh: u32,
    sprite: Option<SpriteBatching>,
}

#[derive(Clone)]
pub struct Item {
    pub node: usize,
    pub shown_with: Option<Switched>,
    pub swapped_to: Option<usize>,
    pub flip: Vec3,
    pub center: Vec3,
    pub middle: Vec3,
    pub surface: Surface,
    pub image: Option<usize>,
    pub part: Part,
    pub instance: Instance,
    pub data: RenderObjectData,
    pub sprite_color: Option<Color>,
    pub material_alpha: f32,
    sprite: Option<SpriteBatching>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switched {
    pub ghost: usize,
    pub materials: Materials,
}

#[derive(Clone, Copy)]
struct SpriteBatching {
    properties: u32,
    vertices: usize,
}

pub struct Batch {
    pub surface: Surface,
    pub image: wgpu::BindGroup,
    pub part: Part,
    pub instances: Range<u32>,
}

#[derive(Default)]
pub struct Shapes {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

pub struct Paint {
    pub shading: Shading,
    pub queue: u32,
    pub image: Option<usize>,
    pub color: [f32; 4],
    pub emission: [f32; 4],
    pub uv_scale_offset: [f32; 4],
    pub metallic_cutoff_smoothness: [f32; 3],
}

impl Paint {
    /// The shaders for particles know no `_Color`, though many of their materials still keep one.
    pub fn tinted(&self, own: [f32; 4]) -> [f32; 4] {
        match self.shading {
            Shading::Sprite => std::array::from_fn(|part| self.color[part] * own[part]),
            shading if shading.uses_particle_colour() => own,
            _ => self.color,
        }
    }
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

fn in_eight_bits(part: f32) -> f32 {
    (part.clamp(0.0, 1.0) * 255.0).round() / 255.0
}

pub fn paint(material: &Material) -> Result<Paint, String> {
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
        metallic_cutoff_smoothness: [
            material.number("_Metallic").unwrap_or_default(),
            if cuts { material.number("_Cutoff").unwrap_or_default() } else { 0.0 },
            material.number("_Glossiness").unwrap_or_default(),
        ],
    })
}

pub fn rows(world: Affine3A) -> [[f32; 4]; 3] {
    let rows = Mat4::from(world).transpose();
    [rows.x_axis.into(), rows.y_axis.into(), rows.z_axis.into()]
}

fn center(mesh: &Mesh) -> Vec3 {
    let points = || mesh.vertices.iter().map(|vertex| Vec3::from(vertex.position));
    let low = points().fold(Vec3::INFINITY, Vec3::min);
    let high = points().fold(Vec3::NEG_INFINITY, Vec3::max);
    if low.is_finite() { (low + high) * 0.5 } else { Vec3::ZERO }
}

pub struct Builder<'a> {
    art: &'a Art,
    numbers: &'a RuntimeNumbers,
    pub shapes: Shapes,
    meshes: Vec<Option<Vec<Part>>>,
    sprites: Vec<Option<Vec<Part>>>,
    pub items: Vec<Item>,
    pub not_drawn: BTreeSet<String>,
}

/// A mirrored sprite shows its other side in recordings of the game: the engine turns only meshes over.
fn is_turned_over(world: Affine3A, is_a_sprite: bool) -> bool {
    !is_a_sprite && world.matrix3.determinant() < 0.0
}

impl<'a> Builder<'a> {
    pub fn new(art: &'a Art, numbers: &'a RuntimeNumbers) -> Self {
        Self {
            art,
            numbers,
            shapes: Shapes::default(),
            meshes: vec![None; art.meshes().len()],
            sprites: vec![None; art.sprites().len()],
            items: Vec::new(),
            not_drawn: BTreeSet::new(),
        }
    }

    pub fn add(&mut self, drawable: &Drawable, world: Affine3A) {
        let art = self.art;
        match &drawable.look {
            Look::Mesh(Some(mesh)) => {
                let geometry = &art.meshes()[*mesh];
                let shapes = &mut self.shapes;
                let parts = self.meshes[*mesh].get_or_insert_with(|| shapes.add(geometry)).clone();
                let center = center(geometry);
                let last = parts.len().saturating_sub(1);
                for (index, material) in drawable.materials.iter().enumerate() {
                    if let Some(part) = parts.get(index.min(last)).cloned() {
                        let shape = Shape {
                            flip: Vec3::ONE,
                            part,
                            center,
                            tint: WHITE,
                            sprite_color: None,
                            image: None,
                            material_index: index,
                            mesh: self.numbers.mesh(*mesh) << 16 | index.min(last) as u32,
                            sprite: None,
                        };
                        self.push(drawable, *material, world, shape);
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
                let [x, y] = sprite_data.center;
                let center = Vec3::new(x, y, 0.0);
                let texture_size = sprite_data.image.map_or([0, 0], |image| {
                    let image = &art.images()[image];
                    [image.width, image.height]
                });
                let texture = sprite_data.image.map_or(0, |image| self.numbers.texture(image));
                for part in parts {
                    let shape = Shape {
                        flip,
                        part,
                        center,
                        tint: look.color.map(in_eight_bits),
                        sprite_color: Some(look.color),
                        image: sprite_data.image,
                        material_index: 0,
                        mesh: 0,
                        sprite: Some(SpriteBatching {
                            properties: sprite_properties_hash(texture, texture_size),
                            vertices: sprite_data.mesh.vertices.len(),
                        }),
                    };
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
        let (shader, material_number) = self.numbers.material(material);
        let paint = match paint(&self.art.materials()[material]) {
            Ok(paint) => paint,
            Err(shader) => {
                self.not_drawn.insert(shader);
                return;
            }
        };
        let middle = world.transform_point3(shape.center);
        let world = world * Affine3A::from_scale(shape.flip);
        let tinted = paint.shading == Shading::Sprite;
        let color = std::array::from_fn(|part| paint.color[part] * if tinted { shape.tint[part] } else { 1.0 });
        self.items.push(Item {
            node: drawable.node,
            shown_with: None,
            swapped_to: None,
            flip: shape.flip,
            center: shape.center,
            middle,
            surface: Surface { shading: paint.shading, mirrored: is_turned_over(world, shape.sprite.is_some()) },
            image: shape.image.or(paint.image),
            part: shape.part,
            instance: Instance {
                rows: rows(world),
                color,
                emission: paint.emission,
                uv_scale_offset: paint.uv_scale_offset,
                metallic_cutoff_smoothness: paint.metallic_cutoff_smoothness,
                is_batched: 0,
            },
            data: RenderObjectData {
                node: drawable.node,
                material_index: shape.material_index,
                layer: (drawable.layer, drawable.order),
                queue: paint.queue,
                distance_from_the_origin: distance_from_the_origin(middle),
                shader,
                material: material_number << 20 | shape.sprite.map_or(0, |sprite| sprite.properties & 0xf_ffff),
                mesh: shape.mesh,
                place_in_the_list: self.numbers.place_in_the_list(drawable.node),
            },
            sprite_color: shape.sprite_color,
            material_alpha: paint.color[3],
            sprite: shape.sprite,
        });
    }
}

impl Item {
    pub fn put_at(&mut self, place: Affine3A) {
        self.data.distance_from_the_origin = distance_from_the_origin(place.transform_point3(self.center));
        self.instance.rows = rows(place * Affine3A::from_scale(self.flip));
    }
}

impl AsMut<Item> for Item {
    fn as_mut(&mut self) -> &mut Item {
        self
    }
}

impl AsRef<Item> for Item {
    fn as_ref(&self) -> &Item {
        self
    }
}

pub fn are_in_order<T: AsRef<Item>>(items: &[T], eye: f32) -> bool {
    items.is_sorted_by(|a, b| a.as_ref().data.in_the_order_of_drawing(&b.as_ref().data, eye).is_le())
}

pub fn sort<T: AsRef<Item> + AsMut<Item>>(items: &mut [T], eye: f32) {
    items.sort_by(|a, b| a.as_ref().data.in_the_order_of_drawing(&b.as_ref().data, eye));
    let kind = |item: &Item| item.sprite.map(|sprite| (item.surface, item.data.material, sprite.properties));
    let goes_with = |a: &Item, b: &Item| a.sprite.is_some() && kind(a) == kind(b);
    for together in items.chunk_by_mut(|a, b| goes_with(a.as_ref(), b.as_ref())) {
        let is_small = |own: &SpriteBatching| own.vertices <= MOST_BATCHED_VERTICES;
        let first = together.iter().position(|item| item.as_ref().sprite.as_ref().is_some_and(is_small));
        let first = first.filter(|_| together.len() > 1).unwrap_or(together.len());
        for (index, item) in together.iter_mut().enumerate() {
            item.as_mut().instance.is_batched = if index < first { 0 } else { BATCHED };
        }
    }
}

#[derive(Default)]
pub struct ImageGroups(pub HashMap<Option<usize>, wgpu::BindGroup>);

impl ImageGroups {
    pub fn of(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, items: &[Item]) -> Self {
        let mut groups = HashMap::new();
        for image in items.iter().map(|item| item.image) {
            groups.entry(image).or_insert_with(|| surfaces.images.group(gpu, image.map(|image| &art.images()[image])));
        }
        Self(groups)
    }

    pub fn batches<'a>(&self, items: impl Iterator<Item = &'a Item>) -> Vec<Batch> {
        let mut batches: Vec<Batch> = Vec::new();
        let mut last_image = None;
        for (index, item) in (0..).zip(items) {
            if let Some(batch) = batches.last_mut()
                && (batch.surface, last_image, &batch.part) == (item.surface, Some(item.image), &item.part)
            {
                batch.instances.end = index + 1;
                continue;
            }
            let (image, part) = (self.0[&item.image].clone(), item.part.clone());
            last_image = Some(item.image);
            batches.push(Batch { surface: item.surface, image, part, instances: index..index + 1 });
        }
        batches
    }
}

#[cfg(test)]
mod tint_tests {
    use super::{Paint, Shading, in_eight_bits};

    #[test]
    fn a_particle_has_its_own_color_whatever_its_material_keeps() {
        let yellow = |shading| Paint {
            shading,
            queue: 3000,
            image: None,
            color: [1.0, 0.9, 0.2, 1.0],
            emission: [0.5; 4],
            uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
            metallic_cutoff_smoothness: [0.0; 3],
        };
        let wind = [1.0, 0.5, 1.0, 1.0];
        assert_eq!(yellow(Shading::ParticleBlended).tinted(wind), wind);
        assert_eq!(yellow(Shading::Sprite).tinted(wind), [1.0, 0.45, 0.2, 1.0]);
        assert_eq!(yellow(Shading::Unlit).tinted(wind), [1.0, 0.9, 0.2, 1.0]);
    }

    #[test]
    fn a_sprite_has_its_tint_in_whole_steps_as_in_the_game() {
        let steps = [69.375_f32, 88.125, 206.25, 255.0].map(|part| in_eight_bits(part / 255.0) * 255.0);
        assert_eq!(steps.map(|part| part.round() as u8), [69, 88, 206, 255]);
        assert!(steps.iter().all(|part| (part - part.round()).abs() < 1e-4), "{steps:?}");
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3, Vec4};

    use super::super::forward_shader_render_loop::RenderObjectData;
    use crate::view::EYE_AT_REST;

    use super::{
        BATCHED, Instance, Item, Part, Shading, SpriteBatching, Surface, are_in_order, is_turned_over, rows, sort,
    };

    #[test]
    fn a_mirrored_mesh_is_turned_over_and_a_mirrored_sprite_is_not() {
        let mirrored = Affine3A::from_scale(Vec3::new(-7.36, 0.78, 1.04));
        assert_eq!([false, true].map(|is_a_sprite| is_turned_over(mirrored, is_a_sprite)), [true, false]);
        assert!(!is_turned_over(Affine3A::from_scale(Vec3::new(-1.0, 1.0, -1.0)), false));
    }

    fn sprite(node: usize, properties: u32) -> Item {
        let instance = Instance {
            rows: rows(Affine3A::IDENTITY),
            color: [1.0; 4],
            emission: [0.0; 4],
            uv_scale_offset: Vec4::ZERO.into(),
            metallic_cutoff_smoothness: [0.0; 3],
            is_batched: 0,
        };
        let place_in_the_list = node as i32;
        Item {
            node,
            shown_with: None,
            swapped_to: None,
            flip: Vec3::ONE,
            center: Vec3::ZERO,
            middle: Vec3::ZERO,
            surface: Surface { shading: Shading::Sprite, mirrored: false },
            image: None,
            part: Part { indices: 0..6, base_vertex: 0 },
            instance,
            data: RenderObjectData {
                node,
                place_in_the_list,
                ..RenderObjectData::without_a_material(3000, Vec3::ZERO)
            },
            sprite_color: None,
            material_alpha: 1.0,
            sprite: Some(SpriteBatching { properties, vertices: 4 }),
        }
    }

    #[test]
    fn a_part_that_moves_away_from_the_camera_is_drawn_before_what_stays() {
        let order = |items: &[Item]| items.iter().map(|item| item.node).collect::<Vec<_>>();
        let mut items = [sprite(0, 1), sprite(1, 1), sprite(2, 2)];
        sort(&mut items, EYE_AT_REST.x);
        assert_eq!(order(&items), [0, 1, 2]);
        assert_eq!(items.each_ref().map(|item| item.instance.is_batched), [BATCHED, BATCHED, 0]);
        items[1].put_at(Affine3A::from_translation(Vec3::new(0.0014, -4.0, -11.0)));
        assert!(!are_in_order(&items, EYE_AT_REST.x));
        sort(&mut items, EYE_AT_REST.x);
        assert_eq!(order(&items), [1, 0, 2]);
        items[2].put_at(Affine3A::from_translation(Vec3::new(0.0007, 0.0, 0.0)));
        sort(&mut items, EYE_AT_REST.x);
        assert_eq!(order(&items), [1, 2, 0]);
        assert_eq!(items.each_ref().map(|item| item.instance.is_batched), [0; 3]);
    }
}
