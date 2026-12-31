use super::Material;

const CLAMP: f32 = 1.0;

struct Shared<'a> {
    material: &'a Material,
    gradient_scale: f32,
    weight: f32,
    has_ratios: bool,
}

impl Shared<'_> {
    fn number(&self, name: &str) -> f32 {
        self.material.number(name).unwrap_or_default()
    }

    fn ratio(&self, taken: f32, needed: f32) -> f32 {
        let left = (self.gradient_scale - CLAMP - taken).max(0.0);
        if self.has_ratios { left / (self.gradient_scale * needed.max(1.0)) } else { 1.0 }
    }

    fn taken_by_the_face(&self) -> f32 {
        (self.weight + self.number("_FaceDilate")) * (self.gradient_scale - CLAMP)
    }

    fn glow(&self) -> f32 {
        let (offset, outer) = (self.number("_GlowOffset"), self.number("_GlowOuter"));
        (offset + outer) * self.ratio(self.taken_by_the_face(), offset + outer)
    }

    fn underlay(&self) -> f32 {
        let reach = self.number("_UnderlayOffsetX").abs().max(self.number("_UnderlayOffsetY").abs());
        let grown = self.number("_UnderlayDilate") + self.number("_UnderlaySoftness");
        (reach + grown) * self.ratio(self.taken_by_the_face(), reach + grown)
    }
}

fn shared(material: &Material) -> Option<Shared<'_>> {
    let weight = |name: &str| material.number(name).unwrap_or_default();
    Some(Shared {
        material,
        gradient_scale: material.number("_GradientScale")?,
        weight: weight("_WeightNormal").max(weight("_WeightBold")) / 4.0,
        has_ratios: !material.has_keyword("RATIOS_OFF"),
    })
}

pub fn scale_ratio_a(material: &Material) -> Option<f32> {
    let own = shared(material)?;
    let face = ["_FaceDilate", "_OutlineWidth", "_OutlineSoftness"].map(|name| own.number(name));
    Some(own.ratio(0.0, own.weight + face[0] + face[1] + face[2]))
}

pub fn get_padding(material: &Material, enable_extra_padding: bool) -> f32 {
    const EXTRA: f32 = 4.0;
    let extra = if enable_extra_padding { EXTRA } else { 0.0 };
    let (Some(own), Some(ratio)) = (shared(material), scale_ratio_a(material)) else { return extra };
    let dilate = own.number("_FaceDilate") * ratio;
    let mut reach = own.number("_OutlineWidth") * ratio + own.number("_OutlineSoftness") * ratio + dilate;
    if material.has_keyword("GLOW_ON") {
        reach = reach.max(dilate + own.glow());
    }
    reach = reach.max(dilate).max(0.0);
    if material.has_keyword("UNDERLAY_ON") {
        reach = reach.max(dilate + own.underlay());
    }
    (reach + extra).min(1.0) * own.gradient_scale + 0.5
}

#[cfg(test)]
mod tests {
    use super::{get_padding, scale_ratio_a};
    use crate::draw::Material;

    fn letters(numbers: &[(&str, f32)], keywords: &[&str]) -> Material {
        Material {
            name: "letters".into(),
            shader: "TextMeshPro/Mobile/Distance Field".into(),
            at: ("sharedassets0.assets".into(), 1),
            shader_at: ("sharedassets0.assets".into(), 2),
            keywords: keywords.iter().map(|&keyword| keyword.to_owned()).collect(),
            queue: None,
            images: vec![],
            numbers: numbers.iter().map(|(name, value)| ((*name).to_owned(), *value)).collect(),
            colors: vec![],
        }
    }

    #[test]
    fn plain_letters_have_half_a_texel_around_them_and_grown_ones_what_they_grow_by() {
        let plain = letters(&[("_GradientScale", 10.0), ("_WeightBold", 0.75)], &[]);
        assert_eq!((scale_ratio_a(&plain), get_padding(&plain, false)), (Some(0.9), 0.5));
        assert_eq!(get_padding(&plain, true), 10.5);
        let outlined = [("_GradientScale", 10.0), ("_OutlineWidth", 0.25), ("_FaceDilate", 0.25)];
        assert_eq!(get_padding(&letters(&outlined, &[]), false), 0.45_f32 * 10.0 + 0.5);
        assert_eq!(get_padding(&letters(&outlined, &["RATIOS_OFF"]), false), 5.5);
        let glowing = [("_GradientScale", 10.0), ("_GlowOuter", 0.5)];
        assert_eq!(get_padding(&letters(&glowing, &[]), false), 0.5);
        assert_eq!(get_padding(&letters(&glowing, &["GLOW_ON"]), false), 0.45_f32 * 10.0 + 0.5);
    }
}
