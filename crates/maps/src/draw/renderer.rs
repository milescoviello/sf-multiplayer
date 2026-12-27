use super::Art;
use crate::extract::hierarchy::RawNode;
use crate::unity::{LocalPointer, Pointer, Reader, Result};

const MESH_RENDERER: i32 = 23;
const MESH_FILTER: i32 = 33;
const SPRITE_RENDERER: i32 = 212;

pub struct SpriteLook {
    pub sprite: Option<usize>,
    pub color: [f32; 4],
    pub flip: [bool; 2],
    pub sliced: bool,
    pub tiled: bool,
    pub size: [f32; 2],
}

pub enum Look {
    Mesh(Option<usize>),
    Sprite(SpriteLook),
}

pub struct Drawable {
    pub node: usize,
    pub enabled: bool,
    pub look: Look,
    pub materials: Vec<Option<usize>>,
    pub layer: i16,
    pub order: i16,
}

struct Renderer {
    enabled: bool,
    materials: Vec<LocalPointer>,
    layer: i16,
    order: i16,
}

fn renderer(data: &mut Reader) -> Result<Renderer> {
    data.pointer()?;
    let enabled = data.flag()?;
    data.bytes(5)?;
    data.align();
    data.u32()?;
    data.floats::<8>()?;
    let materials = data.list(Reader::pointer)?;
    data.u32()?;
    for _ in 0..3 {
        data.pointer()?;
    }
    data.i32()?;
    let (layer, order) = (data.i16()?, data.i16()?);
    Ok(Renderer { enabled, materials, layer, order })
}

fn sprite_look(data: &mut Reader) -> Result<(LocalPointer, SpriteLook)> {
    let sprite = data.pointer()?;
    let color = data.floats()?;
    let flip = [data.flag()?, data.flag()?];
    data.align();
    let mode = data.i32()?;
    let size = data.floats()?;
    data.f32()?;
    data.i32()?;
    data.script_bool()?;
    Ok((sprite, SpriteLook { sprite: None, color, flip, sliced: mode == 1, tiled: mode == 2, size }))
}

impl Art {
    pub(super) fn drawable(&mut self, node: usize, raw: &RawNode) -> Result<Option<Drawable>> {
        for component in &raw.components {
            if !matches!(component.class, MESH_RENDERER | SPRITE_RENDERER) {
                continue;
            }
            let mut data = component.at.read()?;
            let renderer = renderer(&mut data)?;
            let look = if component.class == SPRITE_RENDERER {
                let (sprite, look) = sprite_look(&mut data)?;
                Look::Sprite(SpriteLook { sprite: self.sprite(&component.at, sprite)?, ..look })
            } else {
                data.pointer()?;
                Look::Mesh(self.filtered_mesh(raw)?)
            };
            data.finish()?;
            let materials = self.materials_of(&component.at, renderer.materials)?;
            let Renderer { enabled, layer, order, .. } = Renderer { materials: Vec::new(), ..renderer };
            return Ok(Some(Drawable { node, enabled, look, materials, layer, order }));
        }
        Ok(None)
    }

    fn filtered_mesh(&mut self, raw: &RawNode) -> Result<Option<usize>> {
        let Some(filter) = raw.components.iter().find(|component| component.class == MESH_FILTER) else {
            return Ok(None);
        };
        let mut data = filter.at.read()?;
        data.pointer()?;
        let mesh = data.pointer()?;
        data.finish()?;
        self.mesh(&filter.at, mesh)
    }

    fn materials_of(&mut self, at: &Pointer, materials: Vec<LocalPointer>) -> Result<Vec<Option<usize>>> {
        materials.into_iter().map(|material| self.material(at, material)).collect()
    }
}
