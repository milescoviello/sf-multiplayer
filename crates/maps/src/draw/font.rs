use std::collections::HashMap;

use super::Art;
use crate::managed::{Record, Value};
use crate::unity::{LocalPointer, Pointer, Result, fail};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub from_the_top_left: [f32; 2],
    pub size: [f32; 2],
    pub offset: [f32; 2],
    pub advance: f32,
    pub scale: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Font {
    pub name: String,
    pub image: usize,
    pub image_size: [f32; 2],
    pub point_size: f32,
    pub scale: f32,
    pub baseline: f32,
    pub line_height: f32,
    pub ascender: f32,
    pub descender: f32,
    pub padding: f32,
    pub glyphs: HashMap<char, Glyph>,
    pub kerning: HashMap<(char, char), f32>,
    pub bold_weight: f32,
    pub bold_padding: f32,
    pub bold_advance: f32,
    pub italic_slant: f32,
    pub spread: f32,
    pub weight: f32,
    pub weight_ratio: f32,
}

fn records<'a>(settings: &'a Record, list: &str) -> Result<Vec<&'a Record>> {
    let Value::List(found) = settings.get(list)? else { return fail(format!("{list} is no list")) };
    let record = |value: &'a Value| match value {
        Value::Record(record) => Ok(record),
        _ => fail(format!("{list} holds something else than records")),
    };
    found.iter().map(record).collect()
}

fn record<'a>(settings: &'a Record, name: &str) -> Result<&'a Record> {
    match settings.get(name)? {
        Value::Record(record) => Ok(record),
        _ => fail(format!("{name} is no record")),
    }
}

fn letter(settings: &Record, name: &str) -> Result<Option<char>> {
    Ok(u32::try_from(settings.integer(name)?).ok().and_then(char::from_u32))
}

fn glyph(settings: &Record) -> Result<Option<(char, Glyph)>> {
    let pair = |x: &str, y: &str| -> Result<[f32; 2]> { Ok([settings.number(x)?, settings.number(y)?]) };
    let glyph = Glyph {
        from_the_top_left: pair("x", "y")?,
        size: pair("width", "height")?,
        offset: pair("xOffset", "yOffset")?,
        advance: settings.number("xAdvance")?,
        scale: settings.number("scale")?,
    };
    Ok(letter(settings, "id")?.map(|letter| (letter, glyph)))
}

impl Art {
    pub fn fonts(&self) -> &[Font] {
        &self.fonts.items
    }

    pub(super) fn font(&mut self, from: &Pointer, font: LocalPointer, material: LocalPointer) -> Result<Option<usize>> {
        let Some(at) = self.files.follow(from, font)? else { return Ok(None) };
        let Some(material) = self.material(from, material)? else { return fail("a font without a material") };
        let settings = self.settings.read(&self.files, &at)?.values;
        let Value::Reference(atlas) = settings.get("atlas")? else { return fail("a font without an atlas") };
        let Some(image) = self.image(&at, *atlas)? else { return fail("a font without an atlas") };
        let atlas = &self.images.items[image];
        let image_size = [atlas.width as f32, atlas.height as f32];
        let material = &self.materials.items[material];
        let of_material = |name: &str| material.number(name).map_or_else(|| fail(format!("no {name}")), Ok);
        let face = record(&settings, "m_fontInfo")?;
        let mut kerning = HashMap::new();
        for pair in records(record(&settings, "m_kerningInfo")?, "kerningPairs")? {
            if let Some(letters) = letter(pair, "AscII_Left")?.zip(letter(pair, "AscII_Right")?) {
                kerning.insert(letters, pair.number("XadvanceOffset")?);
            }
        }
        let glyphs: Result<Vec<_>> = records(&settings, "m_glyphInfoList")?.into_iter().map(glyph).collect();
        let (spread, weight_ratio) = (of_material("_GradientScale")?, of_material("_ScaleRatioA")?);
        let dilate = of_material("_FaceDilate")?;
        let found = Font {
            name: material.name.clone(),
            image,
            image_size,
            point_size: face.number("PointSize")?,
            scale: face.number("Scale")?,
            baseline: face.number("Baseline")?,
            line_height: face.number("LineHeight")?,
            ascender: face.number("Ascender")?,
            descender: face.number("Descender")?,
            padding: face.number("Padding")?,
            glyphs: glyphs?.into_iter().flatten().collect(),
            kerning,
            bold_weight: of_material("_WeightBold")? / 4.0 + dilate,
            bold_padding: settings.number("boldStyle")? / 4.0 * spread * weight_ratio,
            bold_advance: 1.0 + settings.number("boldSpacing")? * 0.01,
            italic_slant: settings.integer("italicStyle")? as f32 * 0.01,
            spread,
            weight: of_material("_WeightNormal")? / 4.0 + dilate,
            weight_ratio,
        };
        self.fonts.place(&at, || Ok(found)).map(Some)
    }
}
