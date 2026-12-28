use std::collections::BTreeMap;

use crate::unity::{GameFiles, Reader, Result, fail};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Alpha8,
    Rgba8,
    Bc1,
    Bc3,
    Bc7,
}

pub struct Image {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub levels: Vec<Vec<u8>>,
    pub smooth: bool,
    pub repeats: bool,
}

impl PixelFormat {
    fn level_size(self, width: u32, height: u32) -> usize {
        let (width, height) = (width as usize, height as usize);
        let blocks = width.div_ceil(4) * height.div_ceil(4);
        match self {
            Self::Alpha8 => width * height,
            Self::Rgba8 => width * height * 4,
            Self::Bc1 => blocks * 8,
            Self::Bc3 | Self::Bc7 => blocks * 16,
        }
    }
}

const RGB24: i32 = 3;

pub fn image(files: &GameFiles, mut data: Reader) -> Result<Image> {
    let name = data.string()?;
    let [width, height, _, stored, level_count] = [data.i32()?, data.i32()?, data.i32()?, data.i32()?, data.i32()?];
    data.script_bool()?;
    let [_, _, filter, _] = [data.i32()?, data.i32()?, data.i32()?, data.i32()?];
    data.f32()?;
    let wrap = data.i32()?;
    data.i32()?;
    data.i32()?;
    let length = data.length()?;
    let inside = data.bytes(length)?.to_vec();
    data.align();
    let (start, size, file) = (data.u32()?, data.u32()?, data.string()?);
    data.finish()?;
    let bytes = if file.is_empty() { inside } else { files.streamed(&file, start as usize, size as usize)? };
    let format = match stored {
        1 => PixelFormat::Alpha8,
        RGB24 | 4 => PixelFormat::Rgba8,
        10 => PixelFormat::Bc1,
        12 => PixelFormat::Bc3,
        25 => PixelFormat::Bc7,
        other => return fail(format!("texture {name} has format {other}")),
    };
    let mut rest = if stored == RGB24 { with_alpha(&bytes) } else { bytes };
    let (width, height) = (width as u32, height as u32);
    let mut levels = Vec::new();
    for level in 0..level_count {
        let size = format.level_size((width >> level).max(1), (height >> level).max(1));
        if rest.len() < size {
            return fail(format!("texture {name} is cut off at level {level}"));
        }
        let after = rest.split_off(size);
        levels.push(rest);
        rest = after;
    }
    Ok(Image { name, width, height, format, levels, smooth: filter != 0, repeats: wrap == 0 })
}

pub fn dither_images(files: &GameFiles) -> Result<Vec<Image>> {
    const TEXTURE: i32 = 28;
    const COUNT: usize = 64;
    let file = files.file("resources.assets")?;
    let mut found = BTreeMap::new();
    for &path in file.order.iter().filter(|path| file.class(**path) == Some(TEXTURE)) {
        let name = file.object(path)?.string()?;
        let Some(index) = name.strip_prefix("LDR_LLL1_").and_then(|number| number.parse::<usize>().ok()) else {
            continue;
        };
        if index >= COUNT {
            continue;
        }
        let image = image(files, file.object(path)?)?;
        if image.format != PixelFormat::Alpha8
            || image.width != 64
            || image.height != 64
            || image.levels.len() != 1
            || image.smooth
            || !image.repeats
        {
            return fail(format!("dither texture {name} has an unsupported layout"));
        }
        if found.insert(index, image).is_some() {
            return fail(format!("duplicate dither texture {name}"));
        }
    }
    if found.len() != COUNT {
        return fail(format!("found {} of {COUNT} dither textures", found.len()));
    }
    Ok(found.into_values().collect())
}

fn with_alpha(rgb: &[u8]) -> Vec<u8> {
    rgb.as_chunks::<3>().0.iter().flat_map(|[red, green, blue]| [*red, *green, *blue, 255]).collect()
}
