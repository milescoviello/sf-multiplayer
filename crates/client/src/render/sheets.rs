use std::collections::HashMap;

use sf_maps::draw::Art;

use super::Gpu;
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};
use crate::board::{Ink, Sheet};

const PICTURES: Surface = Surface { shading: Shading::SheetImage, mirrored: false };
const LETTERS: Surface = Surface { shading: Shading::SheetLetters, mirrored: false };

pub struct Sheets {
    images: HashMap<Option<usize>, wgpu::BindGroup>,
}

impl Sheets {
    pub fn new(gpu: &Gpu, surfaces: &mut Surfaces, art: &Art, images: impl IntoIterator<Item = usize>) -> Self {
        surfaces.prepare(gpu, PICTURES);
        surfaces.prepare(gpu, LETTERS);
        let mut groups = HashMap::from([(None, surfaces.images.group(gpu, None))]);
        for image in images {
            groups.entry(Some(image)).or_insert_with(|| surfaces.images.group(gpu, Some(&art.images()[image])));
        }
        Self { images: groups }
    }

    pub fn draw(&self, gpu: &Gpu, surfaces: &Surfaces, pass: &mut wgpu::RenderPass<'_>, sheets: &[Sheet]) {
        let quads = sheets.iter().flat_map(|sheet| &sheet.quads);
        let corner = |(at, uv): &(glam::Vec3, glam::Vec2)| Vertex {
            position: at.to_array(),
            normal: [0.0; 3],
            color: [255; 4],
            uv: uv.to_array(),
        };
        let vertices: Vec<Vertex> =
            quads.flat_map(|quad| [0, 1, 2, 0, 2, 3].map(|index| corner(&quad[index]))).collect();
        if vertices.is_empty() {
            return;
        }
        let instances: Vec<Instance> = sheets.iter().map(instance).collect();
        let vertices = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&vertices));
        let instances = gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&instances));
        pass.set_vertex_buffer(0, vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
        let mut first = 0;
        for (number, sheet) in (0..).zip(sheets) {
            let last = first + sheet.quads.len() as u32 * 6;
            if let Some(image) = self.images.get(&sheet.image) {
                pass.set_pipeline(surfaces.of(if sheet.ink == Ink::Image { PICTURES } else { LETTERS }));
                pass.set_bind_group(1, image, &[]);
                pass.draw(first..last, number..number + 1);
            }
            first = last;
        }
    }
}

fn instance(sheet: &Sheet) -> Instance {
    let sharpness = match sheet.ink {
        Ink::Image => [0.0; 2],
        Ink::Letters { spread, weight } => [spread, weight],
    };
    Instance {
        rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
        color: sheet.color,
        emission: [0.0; 4],
        uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
        metallic_cutoff: sharpness,
    }
}
