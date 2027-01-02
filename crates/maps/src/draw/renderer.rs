use super::sprite::bounds_of_a_sprite;
use super::{Art, Gradient};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::extract::scripts;
use crate::managed::Value;
use crate::model::Curve;
use crate::unity::{GameFiles, LocalPointer, Pointer, Reader, Result, fail};

const MESH_RENDERER: i32 = 23;
const MESH_FILTER: i32 = 33;
const SPRITE_RENDERER: i32 = 212;
const PARTICLE_RENDERER: i32 = 199;
const LINE_RENDERER: i32 = 120;
const TRAIL_RENDERER: i32 = 96;

#[derive(Clone)]
pub struct SpriteLook {
    pub sprite: Option<usize>,
    pub color: [f32; 4],
    pub flip: [bool; 2],
    pub sliced: bool,
    pub tiled: bool,
    pub size: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleShape {
    Billboard,
    Stretched,
    Mesh,
}

#[derive(Clone)]
pub struct ParticleLook {
    pub enabled: bool,
    pub shape: ParticleShape,
    pub material: Option<usize>,
    pub material_of_strips: Option<usize>,
    pub mesh: Option<usize>,
    pub largest_share_of_screen: f32,
    pub stretch_by_speed: f32,
    pub stretch: f32,
    pub pivot: [f32; 3],
    pub layer: i16,
    pub order: i16,
}

#[derive(Clone)]
pub struct LineLook {
    pub material: Option<usize>,
    pub hurt_material: Option<usize>,
    pub points: Vec<[f32; 3]>,
    pub through: Vec<usize>,
    pub width: f32,
    pub width_along: Curve,
    pub corner_vertices: i32,
    pub cap_vertices: i32,
    pub layer: i16,
    pub order: i16,
}

impl LineLook {
    pub(super) fn at_new_places(&self, new: impl Fn(usize) -> Option<usize>) -> Option<Self> {
        let through = self.through.iter().map(|node| new(*node)).collect::<Option<_>>()?;
        Some(Self { through, ..self.clone() })
    }
}

#[derive(Clone)]
pub struct TrailLook {
    pub enabled: bool,
    pub material: Option<usize>,
    pub seconds: f32,
    pub width: f32,
    pub width_along: Curve,
    pub color_along: Gradient,
    pub corner_vertices: i32,
    pub cap_vertices: i32,
    pub least_step: f32,
    pub layer: i16,
    pub order: i16,
}

#[derive(Clone)]
pub enum Look {
    Mesh(Option<usize>),
    Sprite(SpriteLook),
}

#[derive(Clone)]
pub struct Drawable {
    pub node: usize,
    pub enabled: bool,
    pub look: Look,
    pub materials: Vec<Option<usize>>,
    pub layer: i16,
    pub order: i16,
    pub place_in_file: i64,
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

pub fn bounds_of_a_sprite_renderer(files: &GameFiles, at: &Pointer) -> Result<[[f32; 3]; 2]> {
    let mut data = at.read()?;
    renderer(&mut data)?;
    let (sprite, look) = sprite_look(&mut data)?;
    if look.sliced || look.tiled {
        return fail("the bounds of a sliced or tiled sprite");
    }
    files.follow(at, sprite)?.map_or(Ok([[0.0; 3]; 2]), |sprite| bounds_of_a_sprite(sprite.read()?, look.flip))
}

pub(super) fn listed(hierarchy: &Hierarchy) -> Result<Vec<usize>> {
    const KINDS: [i32; 5] = [MESH_RENDERER, SPRITE_RENDERER, PARTICLE_RENDERER, LINE_RENDERER, TRAIL_RENDERER];
    let mut places = Vec::new();
    for (node, raw) in hierarchy.nodes.iter().enumerate() {
        let Some(component) = raw.components.iter().find(|part| KINDS.contains(&part.class)) else { continue };
        let mut data = component.at.read()?;
        data.pointer()?;
        if data.flag()? {
            places.push((component.at.path, node));
        }
    }
    places.sort_unstable();
    Ok(places.into_iter().map(|(_, node)| node).collect())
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
            let place_in_file = component.at.path;
            return Ok(Some(Drawable { node, enabled, look, materials, layer, order, place_in_file }));
        }
        Ok(None)
    }

    pub(super) fn line_look(&mut self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<LineLook>> {
        let Some(component) = raw.components.iter().find(|component| component.class == LINE_RENDERER) else {
            return Ok(None);
        };
        let mut data = component.at.read()?;
        let renderer = renderer(&mut data)?;
        let points = data.list(Reader::floats)?;
        let (width, width_along) = (data.f32()?, scripts::curve(&mut data)?);
        super::particles::gradient(&mut data)?;
        let (corner_vertices, cap_vertices) = (data.i32()?, data.i32()?);
        let (alignment, texture_mode) = (data.i32()?, data.i32()?);
        if (alignment, texture_mode) != (0, 0) {
            return fail(format!("a line with alignment {alignment} and texture mode {texture_mode}"));
        }
        data.script_bool()?;
        data.finish()?;
        let mut through = Vec::new();
        let mut hurt_material = None;
        for script in raw.components.iter().filter(|part| part.script.as_deref() == Some("SetLinePositions")) {
            let settings = self.settings.read(&self.files, &script.at)?.values;
            if let Value::Reference(material) = settings.get("dmgMat")? {
                hurt_material = self.material(&script.at, *material)?;
            }
            let Value::List(places) = settings.get("transforms")?.clone() else {
                return fail("a line without its list of places");
            };
            for place in places {
                let Value::Reference(place) = place else { return fail("a line through something without a place") };
                through.extend(hierarchy.owner(&self.files, &script.at, place)?);
            }
        }
        let material = renderer.materials.first().copied().unwrap_or_default();
        let material = self.material(&component.at, material)?;
        let Renderer { layer, order, .. } = renderer;
        let (corner_vertices, cap_vertices) = (corner_vertices.max(0), cap_vertices.max(0));
        Ok(Some(LineLook {
            material,
            hurt_material,
            points,
            through,
            width,
            width_along,
            corner_vertices,
            cap_vertices,
            layer,
            order,
        }))
    }

    pub(super) fn trail_look(&mut self, raw: &RawNode) -> Result<Option<TrailLook>> {
        let Some(component) = raw.components.iter().find(|component| component.class == TRAIL_RENDERER) else {
            return Ok(None);
        };
        let mut data = component.at.read()?;
        let Renderer { enabled, materials, layer, order } = renderer(&mut data)?;
        let seconds = data.f32()?;
        let (width, width_along) = (data.f32()?, scripts::curve(&mut data)?);
        let color_along = super::particles::gradient(&mut data)?;
        let (corner_vertices, cap_vertices) = (data.i32()?, data.i32()?);
        let (alignment, texture_mode) = (data.i32()?, data.i32()?);
        if (alignment, texture_mode) != (0, 0) {
            return fail(format!("a trail with alignment {alignment} and texture mode {texture_mode}"));
        }
        let least_step = data.f32()?;
        data.script_bool()?;
        data.finish()?;
        let material = self.material(&component.at, materials.first().copied().unwrap_or_default())?;
        Ok(Some(TrailLook {
            enabled,
            material,
            seconds,
            width,
            width_along,
            color_along,
            corner_vertices,
            cap_vertices,
            least_step,
            layer,
            order,
        }))
    }

    pub(super) fn particle_look(&mut self, raw: &RawNode) -> Result<Option<ParticleLook>> {
        let Some(component) = raw.components.iter().find(|component| component.class == PARTICLE_RENDERER) else {
            return Ok(None);
        };
        let mut data = component.at.read()?;
        let renderer = renderer(&mut data)?;
        let shape = match data.i32()? {
            0 => ParticleShape::Billboard,
            1 => ParticleShape::Stretched,
            4 => ParticleShape::Mesh,
            other => return fail(format!("particle render mode {other}")),
        };
        let [_, largest_share_of_screen, _, stretch_by_speed, stretch, _, _] = data.floats()?;
        data.i32()?;
        let pivot = data.floats()?;
        data.i32()?;
        data.list(Reader::u8)?;
        let mesh = data.pointer()?;
        for _ in 0..3 {
            data.pointer()?;
        }
        data.finish()?;
        let [material, of_strips] = [0, 1].map(|index| renderer.materials.get(index).copied().unwrap_or_default());
        Ok(Some(ParticleLook {
            enabled: renderer.enabled,
            shape,
            material: self.material(&component.at, material)?,
            material_of_strips: self.material(&component.at, of_strips)?,
            mesh: self.mesh(&component.at, mesh)?,
            largest_share_of_screen,
            stretch_by_speed,
            stretch,
            pivot,
            layer: renderer.layer,
            order: renderer.order,
        }))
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
