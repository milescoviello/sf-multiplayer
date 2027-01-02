use super::mesh::{Mesh, sprite_mesh};
use crate::unity::{LocalPointer, Reader, Result};

pub struct Sprite {
    pub name: String,
    pub image: Option<usize>,
    pub mesh: Mesh,
    pub pixels: [f32; 4],
    pub trimmed: [f32; 4],
    pub trimmed_at: [f32; 2],
    pub border: [f32; 4],
    pub pivot: [f32; 2],
    pub pixels_per_unit: f32,
    pub center: [f32; 2],
}

fn center_and_half([_, _, width, height]: [f32; 4], offset: [f32; 2], pixels_per_unit: f32) -> [[f32; 2]; 2] {
    let side = |size: f32, offset: f32| {
        let (half, offset) = (size / pixels_per_unit * 0.5, offset / pixels_per_unit);
        let (low, high) = (-(offset + half), half - offset);
        [f32::midpoint(high, low), (high - low) * 0.5]
    };
    let ([x, half_width], [y, half_height]) = (side(width, offset[0]), side(height, offset[1]));
    [[x, y], [half_width, half_height]]
}

pub fn bounds_of_a_sprite(mut data: Reader, flip: [bool; 2]) -> Result<[[f32; 3]; 2]> {
    const HALF_A_SPRITE_THICK: f32 = 0.1;
    data.string()?;
    let (pixels, offset) = (data.floats()?, data.floats()?);
    data.floats::<4>()?;
    let [[x, y], [half_width, half_height]] = center_and_half(pixels, offset, data.f32()?);
    let turned = |at: f32, flipped: bool| if flipped { -at } else { at };
    let center = [turned(x, flip[0]), turned(y, flip[1]), 0.0];
    Ok([center, [half_width, half_height, HALF_A_SPRITE_THICK]])
}

pub fn sprite(mut data: Reader) -> Result<(Sprite, LocalPointer)> {
    let name = data.string()?;
    let pixels = data.floats()?;
    let offset = data.floats()?;
    let border = data.floats()?;
    let pixels_per_unit = data.f32()?;
    let pivot = data.floats()?;
    data.u32()?;
    data.script_bool()?;
    let texture = data.pointer()?;
    data.pointer()?;
    let mut mesh = sprite_mesh(&mut data)?;
    let (trimmed, trimmed_at) = (data.floats()?, data.floats()?);
    data.floats::<2>()?;
    data.u32()?;
    let [x_scale, x_offset, y_scale, y_offset] = data.floats()?;
    data.finish()?;
    for vertex in &mut mesh.vertices {
        let [x, y, _] = vertex.position;
        vertex.uv = [x * x_scale + x_offset, y * y_scale + y_offset];
    }
    mesh.name.clone_from(&name);
    let [center, _] = center_and_half(pixels, offset, pixels_per_unit);
    Ok((
        Sprite { name, image: None, mesh, pixels, trimmed, trimmed_at, border, pivot, pixels_per_unit, center },
        texture,
    ))
}
