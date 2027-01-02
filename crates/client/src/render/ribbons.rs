use glam::{Mat4, Vec2, Vec3};
use sf_maps::draw::Art;

use super::pieces::{Paint, Part, paint};
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};
use super::{Draw, Drawing, Gpu, RenderObjectData, RuntimeNumbers};
use crate::figure::Outline;
use crate::line::{CameraMatrices, Stroke};

pub struct Ribbon {
    material: Option<usize>,
    paint: Paint,
    image: wgpu::BindGroup,
}

pub struct Ribbons {
    materials: Vec<Option<Ribbon>>,
    without_a_material: Ribbon,
    numbers: RuntimeNumbers,
}

pub fn flat(outline: &Outline) -> Vec<Vertex> {
    let corner = |(corner, place): (&Vec2, &Vec2)| Vertex {
        position: [0.0, corner.y, corner.x],
        normal: [-1.0, 0.0, 0.0],
        color: [255; 4],
        uv: place.to_array(),
    };
    outline.corners.iter().zip(&outline.places_in_the_texture).map(corner).collect()
}

impl Ribbon {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, material: usize) -> Option<Self> {
        let paint = paint(&art.materials()[material]).ok()?;
        surfaces.prepare(gpu, Surface { shading: paint.shading, mirrored: false });
        let image = surfaces.images.group(gpu, paint.image.map(|image| &art.images()[image]));
        Some(Self { material: Some(material), paint, image })
    }

    fn without_a_material(gpu: &Gpu, surfaces: &mut Surfaces) -> Self {
        const COLOR_OF_THE_ENGINE: [f32; 4] = [1.0, 0.0, 1.0, 1.0];
        let paint = Paint {
            shading: Shading::Unlit,
            queue: 2000,
            image: None,
            color: COLOR_OF_THE_ENGINE,
            emission: [0.0; 4],
            uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
            metallic_cutoff_smoothness: [0.0; 3],
        };
        surfaces.prepare(gpu, Surface { shading: paint.shading, mirrored: false });
        Self { material: None, paint, image: surfaces.images.group(gpu, None) }
    }

    pub fn draw(
        &self,
        drawing: &mut Drawing<'_>,
        numbers: &RuntimeNumbers,
        outline: &Outline,
        own_color: [f32; 4],
    ) -> Option<Draw> {
        if outline.triangles.is_empty() {
            return None;
        }
        let Paint { shading, queue, emission, uv_scale_offset, metallic_cutoff_smoothness, .. } = self.paint;
        let color = self.paint.tinted(own_color);
        let rows = Mat4::IDENTITY.transpose().to_cols_array_2d();
        let rows = [rows[0], rows[1], rows[2]];
        let place = Instance { rows, color, emission, uv_scale_offset, metallic_cutoff_smoothness, is_batched: 0 };
        let middle = Vec3::new(0.0, outline.middle.y, outline.middle.x);
        Some(Draw {
            data: self.material.map_or_else(
                || RenderObjectData::without_a_material(queue, middle),
                |material| numbers.data((material, queue), (0, 0), middle),
            ),
            surface: Surface { shading, mirrored: false },
            image: self.image.clone(),
            vertices: drawing.upload(&flat(outline)),
            indices: drawing.upload(&outline.triangles),
            part: Part { indices: 0..outline.triangles.len() as u32 * 3, base_vertex: 0 },
            places: drawing.upload(&[place]),
            instances: 0..1,
        })
    }
}

impl Ribbons {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, used: &[usize]) -> Self {
        let mut materials: Vec<Option<Ribbon>> = art.materials().iter().map(|_| None).collect();
        for material in used {
            materials[*material] = Ribbon::new(gpu, surfaces, art, *material);
        }
        let without_a_material = Ribbon::without_a_material(gpu, surfaces);
        Self { materials, without_a_material, numbers: RuntimeNumbers::in_our_order(art) }
    }

    pub fn draws(&self, drawing: &mut Drawing<'_>, strokes: &[Stroke<'_>], camera: &CameraMatrices) -> Vec<Draw> {
        let of_a_stroke = |stroke: &Stroke<'_>| {
            let own = match stroke.material {
                Some(material) => self.materials.get(material)?.as_ref()?,
                None => &self.without_a_material,
            };
            own.draw(drawing, &self.numbers, &stroke.outline(camera), [1.0; 4])
        };
        strokes.iter().filter_map(of_a_stroke).collect()
    }
}
