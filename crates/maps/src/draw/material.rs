use std::rc::Rc;

use crate::unity::{LocalPointer, Reader, Result};

pub struct Texturing {
    pub image: usize,
    pub scale: [f32; 2],
    pub offset: [f32; 2],
}

pub struct Material {
    pub name: String,
    pub shader: String,
    pub(super) at: (Rc<str>, i64),
    pub(super) shader_at: (Rc<str>, i64),
    pub keywords: Vec<String>,
    pub queue: Option<u32>,
    pub images: Vec<(String, Texturing)>,
    pub numbers: Vec<(String, f32)>,
    pub colors: Vec<(String, [f32; 4])>,
}

impl Material {
    pub fn image(&self, name: &str) -> Option<&Texturing> {
        find(&self.images, name)
    }

    pub fn number(&self, name: &str) -> Option<f32> {
        find(&self.numbers, name).copied()
    }

    pub fn color(&self, name: &str) -> Option<[f32; 4]> {
        find(&self.colors, name).copied()
    }

    pub fn has_keyword(&self, name: &str) -> bool {
        self.keywords.iter().any(|keyword| keyword == name)
    }
}

fn find<'a, T>(list: &'a [(String, T)], name: &str) -> Option<&'a T> {
    list.iter().find(|(key, _)| key == name).map(|(_, value)| value)
}

pub struct RawMaterial {
    pub name: String,
    pub shader: LocalPointer,
    pub keywords: Vec<String>,
    pub queue: Option<u32>,
    pub images: Vec<(String, LocalPointer, [f32; 2], [f32; 2])>,
    pub numbers: Vec<(String, f32)>,
    pub colors: Vec<(String, [f32; 4])>,
}

pub fn material(mut data: Reader) -> Result<RawMaterial> {
    let name = data.string()?;
    let shader = data.pointer()?;
    let keywords = data.string()?.split_whitespace().map(str::to_owned).collect();
    data.u32()?;
    data.script_bool()?;
    let queue = u32::try_from(data.i32()?).ok();
    data.list(|data| Ok((data.string()?, data.string()?)))?;
    data.list(Reader::string)?;
    let images = data.list(|data| Ok((data.string()?, data.pointer()?, data.floats()?, data.floats()?)))?;
    let numbers = data.list(|data| Ok((data.string()?, data.f32()?)))?;
    let colors = data.list(|data| Ok((data.string()?, data.floats()?)))?;
    data.finish()?;
    Ok(RawMaterial { name, shader, keywords, queue, images, numbers, colors })
}
