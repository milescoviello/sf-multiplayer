use std::collections::HashMap;

use glam::{Mat4, Vec2, Vec3};
use sf_maps::draw::Art;

use super::pieces::rows;
use super::surfaces::{Instance, Shading, Surface, Surfaces, Vertex};
use super::{Drawing, Gpu};
use crate::board::{Ink, Sheet};

const PICTURES: Surface = Surface { shading: Shading::Picture, mirrored: false };
const LETTERS: Surface = Surface { shading: Shading::Letters, mirrored: false };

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

    pub fn draw(&self, drawing: &mut Drawing<'_>, sheets: &[Sheet], (clip_from_world, size): (Mat4, [u32; 2])) {
        let quads = sheets.iter().flat_map(|sheet| &sheet.quads);
        let corner = |(at, uv): &(Vec3, Vec2)| Vertex {
            position: at.to_array(),
            normal: [0.0; 3],
            color: [255; 4],
            uv: uv.to_array(),
        };
        let vertices: Vec<Vertex> =
            quads.flat_map(|quad| [3, 0, 1, 1, 2, 3].map(|index| corner(&quad[index]))).collect();
        if vertices.is_empty() {
            return;
        }
        let pixels = pixels_per_unit(clip_from_world, size);
        let instances: Vec<Instance> = sheets.iter().map(|sheet| instance(sheet, pixels)).collect();
        let (vertices, instances) = (drawing.upload(&vertices), drawing.upload(&instances));
        let pass = &mut drawing.pass;
        pass.set_vertex_buffer(0, vertices.slice());
        pass.set_vertex_buffer(1, instances.slice());
        let mut first = 0;
        for (number, sheet) in (0..).zip(sheets) {
            let last = first + sheet.quads.len() as u32 * 6;
            let [x, y, width, height] = left_by_the_masks(&sheet.masks, clip_from_world, size);
            if let Some(image) = self.images.get(&sheet.image).filter(|_| width > 0 && height > 0) {
                pass.set_scissor_rect(x, y, width, height);
                drawing.surfaces.begin(pass, surface(sheet));
                pass.set_bind_group(1, image, &[]);
                pass.draw(first..last, number..number + 1);
            }
            first = last;
        }
        pass.set_scissor_rect(0, 0, size[0], size[1]);
    }
}

fn left_by_the_masks(masks: &[[Vec3; 4]], clip_from_world: Mat4, [width, height]: [u32; 2]) -> [u32; 4] {
    let size = Vec2::new(width as f32, height as f32);
    let (mut from, mut to) = (Vec2::ZERO, size);
    for mask in masks {
        let corners = mask.map(|corner| {
            let clip = clip_from_world.project_point3(corner);
            Vec2::new(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5) * size
        });
        let first_middle_after = |edge: Vec2| (edge - 0.5).ceil();
        from = from.max(first_middle_after(corners.into_iter().fold(size, Vec2::min)));
        to = to.min(first_middle_after(corners.into_iter().fold(Vec2::ZERO, Vec2::max)));
    }
    let room = (to - from).max(Vec2::ZERO);
    [from.x as u32, from.y as u32, room.x as u32, room.y as u32]
}

fn surface(sheet: &Sheet) -> Surface {
    match sheet.ink {
        Ink::Image => PICTURES,
        Ink::Letters { .. } => LETTERS,
    }
}

fn pixels_per_unit(clip_from_world: Mat4, [width, height]: [u32; 2]) -> Vec2 {
    let [across, up] = [0, 1].map(|row| clip_from_world.row(row).truncate().length());
    Vec2::new(across * width as f32, up * height as f32)
}

fn scale_and_bias_without_perspective(sharpness: f32, edge: f32, pixels_per_unit: Vec2) -> [f32; 2] {
    let pixel = pixels_per_unit.recip();
    let scale = sharpness / pixel.length() * 1.5;
    [scale, edge.mul_add(scale, -0.5)]
}

fn instance(sheet: &Sheet, pixels_per_unit: Vec2) -> Instance {
    let [red, green, blue, alpha] = sheet.color;
    let ([scale, bias], color) = match sheet.ink {
        Ink::Image => ([0.0; 2], sheet.color),
        Ink::Letters { sharpness, edge } => {
            let scale_and_bias = scale_and_bias_without_perspective(sharpness, edge, pixels_per_unit);
            (scale_and_bias, [red * alpha, green * alpha, blue * alpha, alpha])
        }
    };
    Instance {
        rows: rows(sheet.place),
        color,
        emission: [0.0; 4],
        uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
        metallic_cutoff_smoothness: [scale, bias, 0.0],
        is_batched: 0,
    }
}

#[cfg(test)]
mod tests {
    use glam::{Mat4, Vec2, Vec3};

    use super::{left_by_the_masks, pixels_per_unit, scale_and_bias_without_perspective};

    #[test]
    fn letters_are_as_sharp_as_they_are_large_on_the_screen() {
        let view = Mat4::from_scale(Vec3::new(1.0 / 16.0, 1.0 / 9.0, 1.0));
        let pixels = pixels_per_unit(view, [1920, 1080]);
        assert_eq!(pixels, Vec2::new(120.0, 120.0));
        let [scale, bias] = scale_and_bias_without_perspective(0.05, 0.4, pixels);
        assert!(
            (scale - 0.05 * 120.0 / 2.0_f32.sqrt() * 1.5).abs() < 1e-5,
            "a picture twice as large is twice as sharp"
        );
        assert!((bias - (0.4 * scale - 0.5)).abs() < 1e-5, "half of a letter's edge lies on each side of its outline");
    }

    #[test]
    fn a_mask_leaves_the_pixels_whose_middle_is_inside() {
        let mask = |low: f32, high: f32| {
            [Vec3::new(low, low, 0.0), Vec3::new(high, low, 0.0), Vec3::new(high, high, 0.0), Vec3::new(low, high, 0.0)]
        };
        let left = |masks: &[[Vec3; 4]]| left_by_the_masks(masks, Mat4::IDENTITY, [100, 50]);
        assert_eq!(left(&[]), [0, 0, 100, 50]);
        assert_eq!(left(&[mask(-0.5, 0.5)]), [25, 12, 50, 25]);
        assert_eq!(left(&[mask(-0.51, 0.5)]), [24, 12, 51, 26]);
        assert_eq!(left(&[mask(-0.5, 0.5), mask(0.6, 0.9)])[2..], [0, 0]);
    }
}
