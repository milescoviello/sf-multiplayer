use super::Art;
use crate::extract::EDITOR_SCENE;
use crate::unity::{GameFiles, LocalPointer, Pointer, Reader, Result, fail};

const RENDER_SETTINGS: i32 = 104;
const LIGHT: i32 = 108;
const SIDES: usize = 6;

#[derive(Clone, Debug)]
pub struct SceneLight {
    pub ambient_probe: [[f32; 9]; 3],
    pub reflection: Cubemap,
    pub lamp_color: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct Cubemap {
    pub width: u32,
    pub levels: u32,
    pub sides_in_bc6h: Vec<u8>,
}

struct Sky {
    ambient_probe: [[f32; 9]; 3],
    reflection: LocalPointer,
}

fn sky(mut data: Reader) -> Result<Sky> {
    const FROM_A_SKYBOX: i32 = 0;
    data.script_bool()?;
    data.floats::<4>()?;
    data.i32()?;
    data.floats::<3>()?;
    data.floats::<12>()?;
    let intensity = data.f32()?;
    let mode = data.i32()?;
    if mode != FROM_A_SKYBOX || intensity.to_bits() != 1.0_f32.to_bits() {
        return fail(format!("ambient light of the kind {mode} with the intensity {intensity}"));
    }
    data.floats::<4>()?;
    data.pointer()?;
    data.floats::<3>()?;
    data.pointer()?;
    data.pointer()?;
    let (reflects, _, _, reflection_intensity) = (data.i32()?, data.i32()?, data.i32()?, data.f32()?);
    if reflects != FROM_A_SKYBOX || reflection_intensity.to_bits() != 1.0_f32.to_bits() {
        return fail(format!("a reflection of the kind {reflects} with the intensity {reflection_intensity}"));
    }
    data.pointer()?;
    let ambient_probe = [data.floats()?, data.floats()?, data.floats()?];
    Ok(Sky { ambient_probe, reflection: data.pointer()? })
}

fn lamp_color(mut data: Reader) -> Result<[f32; 3]> {
    const DIRECTIONAL: i32 = 1;
    data.pointer()?;
    data.script_bool()?;
    let kind = data.i32()?;
    if kind != DIRECTIONAL {
        return fail(format!("a lamp of the kind {kind}"));
    }
    let [red, green, blue, _] = data.floats()?;
    let intensity = data.f32()?;
    Ok([red, green, blue].map(|part| part * intensity))
}

fn cubemap(files: &GameFiles, mut data: Reader) -> Result<Cubemap> {
    const BC6H: i32 = 24;
    data.string()?;
    let [width, height, size_of_a_side, format, levels] = [(); 5].map(|()| data.i32());
    let (width, size_of_a_side, format, levels) = (width?, size_of_a_side?, format?, levels?);
    data.script_bool()?;
    let (sides, _) = (data.i32()?, data.i32()?);
    if height? != width || format != BC6H || sides != SIDES as i32 {
        return fail(format!("a reflection with {sides} sides in the format {format}"));
    }
    data.i32()?;
    data.i32()?;
    data.f32()?;
    data.i32()?;
    data.i32()?;
    data.i32()?;
    let length = data.length()?;
    let inside = data.bytes(length)?.to_vec();
    data.align();
    let (start, size, file) = (data.u32()?, data.u32()?, data.string()?);
    let bytes = if file.is_empty() { inside } else { files.streamed(&file, start as usize, size as usize)? };
    if bytes.len() != size_of_a_side as usize * SIDES {
        return fail("a reflection that is cut off");
    }
    Ok(Cubemap { width: width as u32, levels: levels as u32, sides_in_bc6h: bytes })
}

impl Art {
    pub fn light_of_the_editor(&self) -> Result<SceneLight> {
        let file = self.files.file(EDITOR_SCENE)?;
        let only = |class: i32| -> Result<Pointer> {
            let mut all = file.order.iter().filter(|path| file.class(**path) == Some(class));
            match (all.next(), all.next()) {
                (Some(path), None) => Ok(Pointer { file: file.clone(), file_name: EDITOR_SCENE.into(), path: *path }),
                _ => fail(format!("the level editor has not one object of the class {class}")),
            }
        };
        let settings = only(RENDER_SETTINGS)?;
        let Sky { ambient_probe, reflection } = sky(settings.read()?)?;
        let Some(reflection) = self.files.follow(&settings, reflection)? else {
            return fail("the level editor has no reflection");
        };
        let reflection = cubemap(&self.files, reflection.read()?)?;
        Ok(SceneLight { ambient_probe, reflection, lamp_color: lamp_color(only(LIGHT)?.read()?)? })
    }
}
