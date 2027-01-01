use glam::{Affine3A, Mat4, Vec3};
use sf_characters::SetColorWhenDamaged;
use sf_maps::draw::{Art, Mesh, Scene};

use super::pieces::{Part, paint};
use super::ribbons::flat;
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex, in_a_byte};
use super::uploads::Uploaded;
use super::{Draw, Drawing, Gpu, RuntimeNumbers, sprite_properties_hash};
use crate::fade_sprite::FadeSprite;
use crate::fight::Limbs;
use crate::figure::Figure;
use crate::line::CameraMatrices;

const SPRITE_QUEUE: u32 = 3000;
const FLAT: Surface = Surface { shading: Shading::Sprite, mirrored: false };

#[derive(Clone, Debug)]
pub struct Player {
    pub limbs: Limbs,
    pub head: Vec3,
    pub color: [f32; 4],
    pub material: usize,
    pub is_hurt: bool,
    pub fade_sprite: FadeSprite,
}

struct Ink {
    material: usize,
    queue: u32,
    shading: Shading,
}

struct HeadShape {
    vertices: Uploaded,
    indices: Uploaded,
    part: Part,
    image: wgpu::BindGroup,
    material: usize,
    properties: u32,
    middle: Vec3,
    layer: (i16, i16),
}

pub struct Figures {
    figure: Figure,
    numbers: RuntimeNumbers,
    hurt: Option<(Ink, [f32; 4])>,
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
        let figure = Figure::new(character);
        let numbers = RuntimeNumbers::in_our_order(art);
        let hurt = figure.hurt_material().and_then(|material| {
            let own = paint(&art.materials()[material]).ok()?;
            surfaces.prepare(gpu, Surface { shading: own.shading, mirrored: false });
            Some((Ink { material, queue: own.queue, shading: own.shading }, own.color))
        });
        let head = figure.head.as_ref().map(|head| {
            let data = &art.sprites()[head.sprite];
            let image = data.image.map(|image| (image, &art.images()[image]));
            let indices: Vec<u32> = data.mesh.parts.iter().flatten().flatten().copied().collect();
            HeadShape {
                vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&corners(&data.mesh))).into(),
                indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)).into(),
                part: Part { indices: 0..indices.len() as u32, base_vertex: 0 },
                image: surfaces.images.group(gpu, image.map(|(_, image)| image)),
                material: head.material,
                properties: image.map_or(0, |(index, image)| {
                    sprite_properties_hash(numbers.texture(index), [image.width, image.height])
                }),
                middle: Vec3::new(data.center[0], data.center[1], 0.0),
                layer: head.layer,
            }
        });
        Self { figure, numbers, hurt, head, plain: surfaces.images.group(gpu, None) }
    }

    pub fn draws(&self, drawing: &mut Drawing<'_>, players: &[Player], camera: &CameraMatrices) -> Vec<Draw> {
        let mut draws = Vec::new();
        for player in players {
            let pose = self.figure.posed(&player.limbs);
            self.add_lines(drawing, (player, &pose), camera, &mut draws);
            draws.extend(self.head(drawing, player, &pose));
        }
        draws
    }

    fn add_lines(
        &self,
        drawing: &mut Drawing<'_>,
        (player, pose): (&Player, &[Affine3A]),
        camera: &CameraMatrices,
        draws: &mut Vec<Draw>,
    ) {
        let own = Ink { material: player.material, queue: SPRITE_QUEUE, shading: FLAT.shading };
        let faded = |[red, green, blue, alpha]: [f32; 4]| [red, green, blue, alpha * player.fade_sprite.alpha];
        for (layer, stroke) in self.figure.lines(pose, player.material, player.is_hurt) {
            let outline = stroke.outline(camera);
            let (ink, color) = match &self.hurt {
                Some((ink, color)) if stroke.material == Some(ink.material) => (ink, *color),
                _ => (&own, player.color),
            };
            let places = drawing.upload(&[instance(Affine3A::IDENTITY, faded(color))]);
            let middle = Vec3::new(0.0, outline.middle.y, outline.middle.x);
            draws.push(Draw {
                data: self.numbers.data((ink.material, ink.queue), layer, middle),
                surface: Surface { shading: ink.shading, mirrored: false },
                image: self.plain.clone(),
                vertices: drawing.upload(&flat(&outline)),
                indices: drawing.upload(&outline.triangles),
                part: Part { indices: 0..outline.triangles.len() as u32 * 3, base_vertex: 0 },
                places,
                instances: 0..1,
            });
        }
    }

    fn head(&self, drawing: &mut Drawing<'_>, player: &Player, pose: &[Affine3A]) -> Option<Draw> {
        let (shape, world) = self.head.as_ref().zip(self.figure.head_at(pose, player.head))?;
        let own = SetColorWhenDamaged { is_red: player.is_hurt };
        let [red, green, blue, alpha] = own.sprite_color(player.color);
        let color = [red, green, blue, alpha * player.fade_sprite.alpha].map(in_a_byte);
        let mut data =
            self.numbers.data((shape.material, SPRITE_QUEUE), shape.layer, world.transform_point3(shape.middle));
        data.material |= shape.properties & 0xf_ffff;
        Some(Draw {
            data,
            surface: FLAT,
            image: shape.image.clone(),
            vertices: shape.vertices.clone(),
            indices: shape.indices.clone(),
            part: shape.part.clone(),
            places: drawing.upload(&[instance(world, color)]),
            instances: 0..1,
        })
    }
}
