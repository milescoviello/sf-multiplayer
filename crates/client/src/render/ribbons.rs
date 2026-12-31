use glam::{Mat4, Vec2, Vec3};
use sf_maps::draw::Art;

use super::pieces::{Paint, Part, paint};
use super::surfaces::{Instance, Surface, Surfaces, Vertex};
use super::{Draw, Drawing, Gpu, RuntimeNumbers};
use crate::figure::Outline;

pub struct Ribbons {
    materials: Vec<Option<(Paint, wgpu::BindGroup)>>,
    numbers: RuntimeNumbers,
}

pub fn flat(outline: &Outline) -> Vec<Vertex> {
    let corner = |corner: &Vec2| Vertex {
        position: [0.0, corner.y, corner.x],
        normal: [-1.0, 0.0, 0.0],
        color: [255; 4],
        uv: [0.0; 2],
    };
    outline.corners.iter().map(corner).collect()
}

impl Ribbons {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, used: &[usize]) -> Self {
        let mut materials: Vec<Option<(Paint, wgpu::BindGroup)>> = art.materials().iter().map(|_| None).collect();
        for material in used {
            let Ok(paint) = paint(&art.materials()[*material]) else { continue };
            surfaces.prepare(gpu, Surface { shading: paint.shading, mirrored: false });
            let image = surfaces.images.group(gpu, paint.image.map(|image| &art.images()[image]));
            materials[*material] = Some((paint, image));
        }
        Self { materials, numbers: RuntimeNumbers::in_our_order(art) }
    }

    pub fn draws(&self, drawing: &mut Drawing<'_>, ribbons: &[(usize, Outline)]) -> Vec<Draw> {
        let rows = Mat4::IDENTITY.transpose().to_cols_array_2d();
        let of_a_ribbon = |(material, outline): &(usize, Outline)| {
            let (paint, image) = self.materials.get(*material)?.as_ref()?;
            if outline.triangles.is_empty() {
                return None;
            }
            let Paint { shading, queue, color, emission, uv_scale_offset, metallic_cutoff, .. } = *paint;
            let place = Instance {
                rows: [rows[0], rows[1], rows[2]],
                color,
                emission,
                uv_scale_offset,
                metallic_cutoff,
                is_batched: 0,
            };
            Some(Draw {
                data: self.numbers.data((*material, queue), (0, 0), Vec3::new(0.0, outline.middle.y, outline.middle.x)),
                surface: Surface { shading, mirrored: false },
                image: image.clone(),
                vertices: drawing.upload(&flat(outline)),
                indices: drawing.upload(&outline.triangles),
                part: Part { indices: 0..outline.triangles.len() as u32 * 3, base_vertex: 0 },
                places: drawing.upload(&[place]),
                instances: 0..1,
            })
        };
        ribbons.iter().filter_map(of_a_ribbon).collect()
    }
}
