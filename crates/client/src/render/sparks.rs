use glam::{Affine3A, Mat3A, Mat4, Quat, Vec3};
use sf_maps::draw::{Art, ParticleLook, ParticleShape};

use super::pieces::{Paint, Part, paint};
use super::ribbons::Ribbon;
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};
use super::uploads::Uploaded;
use super::{Draw, Drawing, Gpu, RuntimeNumbers};
use crate::particles::{Emitter, Particle};

const TOWARDS_VIEWER: Vec3 = Vec3::NEG_X;
const SCREEN_RIGHT: Vec3 = Vec3::NEG_Z;
const SCREEN_HEIGHT: f32 = 20.0;

struct Kind {
    paint: Paint,
    material: usize,
    layer: (i16, i16),
    shape: ParticleShape,
    largest: f32,
    stretch: f32,
    stretch_by_speed: f32,
    part: Part,
    image: wgpu::BindGroup,
    strip: Option<Ribbon>,
}

pub struct Sparks {
    kinds: Vec<Option<Kind>>,
    numbers: RuntimeNumbers,
    vertices: Uploaded,
    indices: Uploaded,
}

fn square() -> ([Vertex; 4], [u32; 6]) {
    let corner = |x: f32, y: f32| Vertex {
        position: [x - 0.5, y - 0.5, 0.0],
        normal: [0.0, 0.0, -1.0],
        color: [255; 4],
        uv: [x, y],
    };
    ([corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], [0, 2, 1, 0, 3, 2])
}

fn facing(turned: f32) -> Quat {
    let camera = Quat::from_mat3a(&Mat3A::from_cols(SCREEN_RIGHT.into(), Vec3::Y.into(), (-TOWARDS_VIEWER).into()));
    camera * Quat::from_rotation_z(-turned)
}

impl Kind {
    fn placed(&self, emitter: &Emitter, particle: &Particle) -> Affine3A {
        let frame = emitter.placed();
        let at = frame.transform_point3(particle.position);
        let whole = emitter.size(particle) * emitter.scale();
        let size = whole.min(Vec3::splat(self.largest));
        match self.shape {
            ParticleShape::Billboard => {
                let flat = Vec3::new(size.x, size.y, 1.0);
                Affine3A::from_scale_rotation_translation(flat, facing(particle.rotation.z), at)
            }
            ParticleShape::Stretched => {
                let motion = frame.transform_vector3(particle.moving);
                let along = motion.reject_from(TOWARDS_VIEWER).normalize_or(Vec3::Y);
                let reach = size.y * self.stretch + motion.length() * self.stretch_by_speed;
                let across = along.cross(TOWARDS_VIEWER);
                let matrix3 = Mat3A::from_cols((across * size.x).into(), (along * reach).into(), TOWARDS_VIEWER.into());
                Affine3A { matrix3, translation: (at - along * reach / 2.0).into() }
            }
            ParticleShape::Mesh => {
                let size = if frame == Affine3A::IDENTITY { whole } else { emitter.size(particle) };
                frame * Affine3A::from_scale_rotation_translation(size, emitter.turned(particle), particle.position)
            }
        }
    }

    fn instances(&self, emitter: &Emitter) -> Vec<Instance> {
        let Paint { emission, uv_scale_offset, metallic_cutoff, .. } = self.paint;
        let coloured = self.paint.shading.uses_particle_colour();
        let tint = if self.paint.shading == Shading::Sprite { self.paint.color } else { [1.0; 4] };
        let tinted = |color: [f32; 4]| std::array::from_fn(|part| color[part] * tint[part]);
        emitter
            .particles
            .iter()
            .map(|particle| {
                let rows = Mat4::from(self.placed(emitter, particle)).transpose();
                let color = if coloured { tinted(emitter.color(particle)) } else { self.paint.color };
                let rows = [rows.x_axis.into(), rows.y_axis.into(), rows.z_axis.into()];
                Instance { rows, color, emission, uv_scale_offset, metallic_cutoff, is_batched: 0 }
            })
            .collect()
    }
}

impl Sparks {
    pub fn new<'a>(
        gpu: &Gpu,
        surfaces: &mut Surfaces,
        art: &Art,
        looks: impl IntoIterator<Item = &'a ParticleLook>,
    ) -> Self {
        let (corners, order) = square();
        let (mut vertices, mut indices) = (corners.to_vec(), order.to_vec());
        let mut kinds = Vec::new();
        for look in looks {
            let material = look.material.filter(|_| look.enabled);
            let paint = material.and_then(|material| Some((material, paint(&art.materials()[material]).ok()?)));
            let mesh = look.mesh.filter(|_| look.shape == ParticleShape::Mesh);
            let Some((material, paint)) = paint.filter(|_| look.shape != ParticleShape::Mesh || mesh.is_some()) else {
                kinds.push(None);
                continue;
            };
            let (indices_of_the_shape, base_vertex) = mesh.map_or((0..order.len() as u32, 0), |mesh| {
                let (first, base) = (indices.len() as u32, vertices.len() as i32);
                let mesh = &art.meshes()[mesh];
                vertices.extend(mesh.vertices.iter().map(|vertex| Vertex {
                    position: vertex.position,
                    normal: vertex.normal,
                    color: vertex.color,
                    uv: vertex.uv,
                }));
                indices.extend(mesh.parts.iter().flatten().flatten());
                (first..indices.len() as u32, base)
            });
            surfaces.prepare(gpu, Surface { shading: paint.shading, mirrored: false });
            kinds.push(Some(Kind {
                material,
                layer: (look.layer, look.order),
                shape: look.shape,
                largest: look.largest_share_of_screen * SCREEN_HEIGHT,
                stretch: look.stretch,
                stretch_by_speed: look.stretch_by_speed,
                part: Part { indices: indices_of_the_shape, base_vertex },
                image: surfaces.images.group(gpu, paint.image.map(|image| &art.images()[image])),
                paint,
                strip: look.material_of_strips.and_then(|material| Ribbon::new(gpu, surfaces, art, material)),
            }));
        }
        Self {
            kinds,
            numbers: RuntimeNumbers::in_our_order(art),
            vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&vertices)).into(),
            indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)).into(),
        }
    }

    pub fn draws<'a>(
        &self,
        drawing: &mut Drawing<'_>,
        emitters: impl IntoIterator<Item = (usize, &'a Emitter)>,
    ) -> Vec<Draw> {
        let emitters = emitters.into_iter().filter(|(_, emitter)| !emitter.particles.is_empty());
        let mut strips = Vec::new();
        let of_an_emitter = |(kind, emitter): (usize, &Emitter)| {
            let kind = self.kinds[kind].as_ref()?;
            strips.extend(kind.strip.iter().flat_map(|strip| {
                let own = emitter.strips(kind.shape);
                own.filter_map(|own| strip.draw(drawing, &self.numbers, &own.outline, own.color)).collect::<Vec<_>>()
            }));
            let instances = kind.instances(emitter);
            let places = || instances.iter().map(|own| Vec3::from(own.rows.map(|row| row[3])));
            let low = places().fold(Vec3::INFINITY, Vec3::min);
            let high = places().fold(Vec3::NEG_INFINITY, Vec3::max);
            Some(Draw {
                data: self.numbers.data((kind.material, kind.paint.queue), kind.layer, (low + high) / 2.0),
                surface: Surface { shading: kind.paint.shading, mirrored: false },
                image: kind.image.clone(),
                vertices: self.vertices.clone(),
                indices: self.indices.clone(),
                part: kind.part.clone(),
                places: drawing.upload(&instances),
                instances: 0..instances.len() as u32,
            })
        };
        let mut draws: Vec<Draw> = emitters.filter_map(of_an_emitter).collect();
        draws.extend(strips);
        draws
    }
}
