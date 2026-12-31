use glam::Mat4;
use sf_maps::draw::Art;

use super::pieces::{Paint, paint};
use super::surfaces::{Instance, Surface, Surfaces, Vertex};
use super::{Drawing, Gpu};
use crate::figure::Outline;

pub struct Ribbons {
    materials: Vec<Option<(Paint, wgpu::BindGroup)>>,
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
        Self { materials }
    }

    pub fn draw(&self, drawing: &mut Drawing<'_>, ribbons: &[(usize, Outline)], are_see_through: bool) {
        let rows = Mat4::IDENTITY.transpose().to_cols_array_2d();
        for (material, outline) in ribbons {
            let Some((paint, image)) = self.materials.get(*material).and_then(Option::as_ref) else { continue };
            if outline.triangles.is_empty() || paint.shading.is_see_through() != are_see_through {
                continue;
            }
            let corner = |corner: &glam::Vec2| Vertex {
                position: [0.0, corner.y, corner.x],
                normal: [-1.0, 0.0, 0.0],
                color: [255; 4],
                uv: [0.0; 2],
            };
            let vertices: Vec<Vertex> = outline.corners.iter().map(corner).collect();
            let (vertices, indices) = (drawing.upload(&vertices), drawing.upload(&outline.triangles));
            let Paint { color, emission, uv_scale_offset, metallic_cutoff, .. } = *paint;
            let place = Instance {
                rows: [rows[0], rows[1], rows[2]],
                color,
                emission,
                uv_scale_offset,
                metallic_cutoff,
                is_batched: 0,
            };
            let place = drawing.upload(&[place]);
            let pass = &mut drawing.pass;
            pass.set_pipeline(drawing.surfaces.of(Surface { shading: paint.shading, mirrored: false }));
            pass.set_bind_group(1, image, &[]);
            pass.set_vertex_buffer(0, vertices.slice());
            pass.set_vertex_buffer(1, place.slice());
            pass.set_index_buffer(indices.slice(), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..outline.triangles.len() as u32 * 3, 0, 0..1);
        }
    }
}
