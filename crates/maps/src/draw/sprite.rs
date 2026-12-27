use super::mesh::{Mesh, sprite_mesh};
use crate::unity::{LocalPointer, Reader, Result};

pub struct Sprite {
    pub name: String,
    pub image: Option<usize>,
    pub mesh: Mesh,
    pub pixels: [f32; 4],
    pub border: [f32; 4],
    pub pivot: [f32; 2],
    pub pixels_per_unit: f32,
}

pub fn sprite(mut data: Reader) -> Result<(Sprite, LocalPointer)> {
    let name = data.string()?;
    let pixels = data.floats()?;
    data.floats::<2>()?;
    let border = data.floats()?;
    let pixels_per_unit = data.f32()?;
    let pivot = data.floats()?;
    data.u32()?;
    data.script_bool()?;
    let texture = data.pointer()?;
    data.pointer()?;
    let mut mesh = sprite_mesh(&mut data)?;
    data.floats::<4>()?;
    data.floats::<2>()?;
    data.floats::<2>()?;
    data.u32()?;
    let [x_scale, x_offset, y_scale, y_offset] = data.floats()?;
    data.finish()?;
    for vertex in &mut mesh.vertices {
        let [x, y, _] = vertex.position;
        vertex.uv = [x * x_scale + x_offset, y * y_scale + y_offset];
    }
    mesh.name.clone_from(&name);
    Ok((Sprite { name, image: None, mesh, pixels, border, pivot, pixels_per_unit }, texture))
}
