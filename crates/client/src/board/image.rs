use glam::Vec2;
use sf_maps::draw::{Art, Filling, Picture, Sprite};

use super::filled::Fill;
use crate::letters::Corner;

const WHOLE: [Vec2; 2] = [Vec2::ZERO, Vec2::ONE];

#[derive(Clone)]
pub struct Cutout {
    pub image: Option<usize>,
    size: Vec2,
    pixels_per_unit: f32,
    border: [Vec2; 2],
    padding: [Vec2; 2],
    outer_uv: [Vec2; 2],
    inner_uv: [Vec2; 2],
}

impl Cutout {
    pub fn of(sprite: &Sprite, art: &Art) -> Self {
        const REFERENCE_PIXELS_PER_UNIT: f32 = 100.0;
        let [_, _, width, height] = sprite.pixels;
        let [left, bottom, right, top] = sprite.border;
        let [x, y, trimmed_width, trimmed_height] = sprite.trimmed;
        let texel_size = sprite.image.map_or(Vec2::ONE, |image| {
            let image = &art.images()[image];
            Vec2::new(1.0 / image.width as f32, 1.0 / image.height as f32)
        });
        let (size, low, high) = (Vec2::new(width, height), Vec2::new(left, bottom), Vec2::new(right, top));
        let (from, trimmed, before) =
            (Vec2::new(x, y), Vec2::new(trimmed_width, trimmed_height), Vec2::from(sprite.trimmed_at));
        let after = size - (before + trimmed);
        Self {
            image: sprite.image,
            size,
            pixels_per_unit: sprite.pixels_per_unit / REFERENCE_PIXELS_PER_UNIT,
            border: [low, high],
            padding: [before, after],
            outer_uv: [texel_size * from, (trimmed + from) * texel_size],
            inner_uv: [((from + low) - before) * texel_size, ((trimmed + from) - (high - after)) * texel_size],
        }
    }

    fn has_border(&self) -> bool {
        self.border != [Vec2::ZERO; 2]
    }

    fn drawing_dimensions(&self, [mut low, high]: [Vec2; 2], pivot: Vec2, should_preserve_aspect: bool) -> [Vec2; 2] {
        let mut size = high - low;
        let pixels = self.size.round();
        let [from, to] = [self.padding[0] / pixels, (pixels - self.padding[1]) / pixels];
        if should_preserve_aspect && self.size.length_squared() > 0.0 {
            let ratio = self.size.x / self.size.y;
            if ratio > size.x / size.y {
                let height = size.y;
                size.y = size.x * (1.0 / ratio);
                low.y += (height - size.y) * pivot.y;
            } else {
                let width = size.x;
                size.x = size.y * ratio;
                low.x += (width - size.x) * pivot.x;
            }
        }
        [low + size * from, low + size * to]
    }

    fn sliced(&self, [low, high]: [Vec2; 2], has_middle: bool) -> Vec<[Corner; 4]> {
        let size = high - low;
        let [mut before, mut after] = self.border.map(|border| border / self.pixels_per_unit);
        for axis in 0..2 {
            let both = before[axis] + after[axis];
            if size[axis] < both && both != 0.0 {
                before[axis] *= size[axis] / both;
                after[axis] *= size[axis] / both;
            }
        }
        let padding = self.padding.map(|padding| padding / self.pixels_per_unit);
        let places = [padding[0], before, size - after, size - padding[1]].map(|place| place + low);
        let uv = [self.outer_uv[0], self.inner_uv[0], self.inner_uv[1], self.outer_uv[1]];
        let mut quads = Vec::new();
        for (column, row) in (0..3).flat_map(|column| (0..3).map(move |row| (column, row))) {
            let part =
                |of: &[Vec2; 4]| [Vec2::new(of[column].x, of[row].y), Vec2::new(of[column + 1].x, of[row + 1].y)];
            let [from, to] = part(&places);
            if from.cmpne(to).all() && (has_middle || (column, row) != (1, 1)) {
                quads.push(quad([from, to], part(&uv)));
            }
        }
        quads
    }
}

pub fn quad([low, high]: [Vec2; 2], [uv_low, uv_high]: [Vec2; 2]) -> [Corner; 4] {
    let corner = |x: f32, y: f32, u: f32, v: f32| Corner { at: Vec2::new(x, y), uv: Vec2::new(u, v) };
    [
        corner(low.x, low.y, uv_low.x, uv_low.y),
        corner(low.x, high.y, uv_low.x, uv_high.y),
        corner(high.x, high.y, uv_high.x, uv_high.y),
        corner(high.x, low.y, uv_high.x, uv_low.y),
    ]
}

pub fn populate_mesh(picture: &Picture, cutout: Option<&Cutout>, rect: [Vec2; 2], pivot: Vec2) -> Vec<[Corner; 4]> {
    let Some(cutout) = cutout else { return vec![quad(rect, WHOLE)] };
    let simple = |preserve_aspect| quad(cutout.drawing_dimensions(rect, pivot, preserve_aspect), cutout.outer_uv);
    match picture.filling {
        Filling::Sliced { has_middle } if cutout.has_border() => cutout.sliced(rect, has_middle),
        Filling::Sliced { .. } => vec![simple(false)],
        Filling::Partly { method, origin, share, clockwise } => {
            let dimensions = cutout.drawing_dimensions(rect, pivot, picture.keeps_its_shape);
            Fill { method, origin: origin as usize, amount: share, clockwise }.quads(dimensions, cutout.outer_uv)
        }
        Filling::Solid | Filling::Whole | Filling::Tiled => vec![simple(picture.keeps_its_shape)],
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use sf_maps::draw::Filling;

    use super::{Cutout, populate_mesh};
    use crate::invented_screen::picture;

    const RECT: [Vec2; 2] = [Vec2::new(-16.0, -8.0), Vec2::new(16.0, 8.0)];
    const MIDDLE: Vec2 = Vec2::splat(0.5);

    fn cutout() -> Cutout {
        Cutout {
            image: None,
            size: Vec2::new(8.0, 8.0),
            pixels_per_unit: 1.0,
            border: [Vec2::new(2.0, 2.0), Vec2::new(3.0, 3.0)],
            padding: [Vec2::new(1.0, 0.0), Vec2::new(0.0, 2.0)],
            outer_uv: [Vec2::new(0.25, 0.0), Vec2::new(1.0, 0.75)],
            inner_uv: [Vec2::new(0.375, 0.25), Vec2::new(0.625, 0.625)],
        }
    }

    #[test]
    fn a_trimmed_sprite_leaves_its_trimmed_sides_free() {
        let [simple] = populate_mesh(&picture(), Some(&cutout()), RECT, MIDDLE)[..] else { panic!("one piece") };
        assert_eq!([simple[0].at, simple[2].at], [Vec2::new(-12.0, -8.0), Vec2::new(16.0, 4.0)]);
        assert_eq!([simple[0].uv, simple[2].uv], cutout().outer_uv);
    }

    #[test]
    fn a_picture_that_keeps_its_shape_stays_at_its_pivot() {
        let kept = sf_maps::draw::Picture { keeps_its_shape: true, ..picture() };
        let [simple] = populate_mesh(&kept, Some(&cutout()), RECT, MIDDLE)[..] else { panic!("one piece") };
        assert_eq!([simple[0].at, simple[2].at], [Vec2::new(-6.0, -8.0), Vec2::new(8.0, 4.0)]);
    }

    #[test]
    fn the_borders_of_a_sliced_sprite_keep_their_size() {
        let sliced = sf_maps::draw::Picture { filling: Filling::Sliced { has_middle: false }, ..picture() };
        let quads = populate_mesh(&sliced, Some(&cutout()), RECT, MIDDLE);
        assert_eq!(quads.len(), 8);
        assert_eq!([quads[0][0].at, quads[0][2].at], [Vec2::new(-15.0, -8.0), Vec2::new(-14.0, -6.0)]);
        assert_eq!([quads[7][0].at, quads[7][2].at], [Vec2::new(13.0, 5.0), Vec2::new(16.0, 6.0)]);
        let narrow = [Vec2::ZERO, Vec2::new(2.5, 16.0)];
        let quads = populate_mesh(&sliced, Some(&cutout()), narrow, MIDDLE);
        assert_eq!(quads.len(), 3);
        assert_eq!([quads[0][0].at.x, quads[0][2].at.x], [1.0, 2.5]);
    }
}
