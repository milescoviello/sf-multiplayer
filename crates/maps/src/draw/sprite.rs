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

fn center([_, _, width, height]: [f32; 4], offset: [f32; 2], pixels_per_unit: f32) -> [f32; 2] {
    let middle = |size: f32, offset: f32| {
        let (half, offset) = (size / pixels_per_unit * 0.5, offset / pixels_per_unit);
        f32::midpoint(half - offset, -(offset + half))
    };
    [middle(width, offset[0]), middle(height, offset[1])]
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
    Ok((
        Sprite {
            name,
            image: None,
            mesh,
            pixels,
            trimmed,
            trimmed_at,
            border,
            pivot,
            pixels_per_unit,
            center: center(pixels, offset, pixels_per_unit),
        },
        texture,
    ))
}
