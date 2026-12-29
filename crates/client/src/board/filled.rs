use std::f32::consts::FRAC_PI_2;

use glam::Vec2;
use sf_physics::script::lerp;

use crate::letters::Corner;

type Four = [Vec2; 4];

const HORIZONTAL: i64 = 0;
const VERTICAL: i64 = 1;
const RADIAL_90: i64 = 2;
const RADIAL_180: i64 = 3;
const NOTHING: f32 = 0.001;
const EVERYTHING: f32 = 0.999;

#[derive(Clone, Copy)]
pub struct Fill {
    pub method: i64,
    pub origin: usize,
    pub amount: f32,
    pub clockwise: bool,
}

fn corners([low, high]: [Vec2; 2]) -> Four {
    [low, Vec2::new(low.x, high.y), high, Vec2::new(high.x, low.y)]
}

fn part_of([low, high]: [Vec2; 2], [from, to]: [Vec2; 2]) -> Four {
    let at = |share: Vec2| Vec2::new(lerp(low.x, high.x, share.x), lerp(low.y, high.y, share.y));
    corners([at(from), at(to)])
}

fn radial_cut(xy: &mut Four, uv: &mut Four, fill: f32, clockwise: bool, corner: usize) -> bool {
    if fill < NOTHING {
        return false;
    }
    let invert = clockwise != (corner % 2 == 1);
    if !invert && fill > EVERYTHING {
        return true;
    }
    let share = if invert { 1.0 - fill } else { fill };
    let angle = f64::from(share * FRAC_PI_2);
    let (cos, sin) = (angle.cos() as f32, angle.sin() as f32);
    cut(xy, [cos, sin], invert, corner);
    cut(uv, [cos, sin], invert, corner);
    true
}

fn cut(xy: &mut Four, [mut cos, mut sin]: [f32; 2], invert: bool, corner: usize) {
    let [next, across, last] = [1, 2, 3].map(|step| (corner + step) % 4);
    let along = |xy: &Four, axis: usize, share: f32| lerp(xy[corner][axis], xy[across][axis], share);
    let (first, second) = if corner % 2 == 1 { (0, 1) } else { (1, 0) };
    let [small, large] = if corner % 2 == 1 { [&mut cos, &mut sin] } else { [&mut sin, &mut cos] };
    if *large > *small {
        (*small, *large) = (*small / *large, 1.0);
        if invert == (corner % 2 == 1) {
            xy[next][first] = along(xy, first, *small);
            xy[across][first] = xy[next][first];
        }
    } else if *small > *large {
        (*large, *small) = (*large / *small, 1.0);
        if invert != (corner % 2 == 1) {
            xy[across][second] = along(xy, second, *large);
            xy[last][second] = xy[across][second];
        }
    } else {
        (*small, *large) = (1.0, 1.0);
    }
    if corner % 2 == 1 {
        if invert {
            xy[next].y = along(xy, 1, sin);
        } else {
            xy[last].x = along(xy, 0, cos);
        }
    } else if invert {
        xy[last].y = along(xy, 1, sin);
    } else {
        xy[next].x = along(xy, 0, cos);
    }
}

impl Fill {
    pub fn quads(&self, rect: [Vec2; 2], uv: [Vec2; 2]) -> Vec<[Corner; 4]> {
        let Self { method, origin, amount, clockwise } = *self;
        if amount < NOTHING {
            return vec![];
        }
        let straight = match method {
            HORIZONTAL => Some(0),
            VERTICAL => Some(1),
            _ => None,
        };
        if let Some(axis) = straight {
            let shortened = |[mut low, mut high]: [Vec2; 2]| {
                let length = (high[axis] - low[axis]) * amount;
                if origin == 1 {
                    low[axis] = high[axis] - length;
                } else {
                    high[axis] = low[axis] + length;
                }
                corners([low, high])
            };
            return vec![together(shortened(rect), shortened(uv))];
        }
        if amount >= 1.0 {
            return vec![together(corners(rect), corners(uv))];
        }
        let piece = |[from, to]: [Vec2; 2], fill: f32, corner: usize| {
            let (mut xy, mut uv) = (part_of(rect, [from, to]), part_of(uv, [from, to]));
            radial_cut(&mut xy, &mut uv, fill.clamp(0.0, 1.0), clockwise, corner).then(|| together(xy, uv))
        };
        match method {
            RADIAL_90 => piece([Vec2::ZERO, Vec2::ONE], amount, origin).into_iter().collect(),
            RADIAL_180 => (0..2)
                .filter_map(|index| {
                    let is_first = index == usize::from(origin > 1);
                    let half = |is_low: bool| if is_low { [0.0, 0.5] } else { [0.5, 1.0] };
                    let ([left, right], [bottom, top]) = if origin.is_multiple_of(2) {
                        (half(is_first), [0.0, 1.0])
                    } else {
                        ([0.0, 1.0], half(!is_first))
                    };
                    let before = if clockwise { index } else { 1 - index };
                    let corner = (index + origin + 3) % 4;
                    piece([Vec2::new(left, bottom), Vec2::new(right, top)], amount * 2.0 - before as f32, corner)
                })
                .collect(),
            _ => (0..4)
                .filter_map(|index| {
                    let left = if index < 2 { 0.0 } else { 0.5 };
                    let bottom = if index == 0 || index == 3 { 0.0 } else { 0.5 };
                    let turn = (index + origin) % 4;
                    let before = if clockwise { turn } else { 3 - turn };
                    let from = Vec2::new(left, bottom);
                    piece([from, from + 0.5], amount * 4.0 - before as f32, (index + 2) % 4)
                })
                .collect(),
        }
    }
}

fn together(xy: Four, uv: Four) -> [Corner; 4] {
    std::array::from_fn(|index| Corner { at: xy[index], uv: uv[index] })
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::{Fill, HORIZONTAL, RADIAL_180};

    const RECT: [Vec2; 2] = [Vec2::new(-2.0, -1.0), Vec2::new(2.0, 1.0)];
    const RADIAL_360: i64 = 4;

    fn area(fill: Fill) -> f32 {
        let quads = fill.quads(RECT, [Vec2::ZERO, Vec2::ONE]);
        let doubled = |[a, b, c]: [Vec2; 3]| (b - a).perp_dot(c - a).abs();
        let of = |quad: [Vec2; 4]| doubled([quad[0], quad[1], quad[2]]) + doubled([quad[2], quad[3], quad[0]]);
        quads.iter().map(|quad| of(quad.map(|corner| corner.at)) / 2.0).sum()
    }

    #[test]
    fn a_bar_is_cut_from_the_side_it_starts_at() {
        let fill = Fill { method: HORIZONTAL, origin: 0, amount: 0.25, clockwise: true };
        let from_the_left = fill.quads(RECT, [Vec2::ZERO, Vec2::ONE]);
        assert_eq!((from_the_left[0][0].at, from_the_left[0][2].at), (RECT[0], Vec2::new(-1.0, 1.0)));
        assert_eq!(from_the_left[0][2].uv, Vec2::new(0.25, 1.0));
        let from_the_right = Fill { origin: 1, ..fill }.quads(RECT, [Vec2::ZERO, Vec2::ONE]);
        assert_eq!((from_the_right[0][0].at, from_the_right[0][2].at), (Vec2::new(1.0, -1.0), RECT[1]));
        assert_eq!(Fill { amount: 0.0, ..fill }.quads(RECT, [Vec2::ZERO, Vec2::ONE]).len(), 0);
    }

    #[test]
    fn a_ring_shows_its_share_whichever_way_it_turns() {
        for (method, clockwise) in [(RADIAL_180, false), (RADIAL_180, true), (RADIAL_360, false), (RADIAL_360, true)] {
            for origin in 0..4 {
                for (amount, wanted) in [(0.25, 2.0), (0.5, 4.0), (0.75, 6.0), (1.0, 8.0)] {
                    let found = area(Fill { method, origin, amount, clockwise });
                    assert!((found - wanted).abs() < 1e-4, "{method} {origin} {clockwise} {amount}: {found}");
                }
            }
        }
    }
}
