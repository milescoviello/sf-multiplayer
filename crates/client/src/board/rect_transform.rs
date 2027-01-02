use glam::{Vec2, Vec3};
use sf_maps::draw::Frame;
use sf_physics::math;

use super::{Board, Laid};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectTransform {
    anchored_position: [f32; 2],
    size_delta: [f32; 2],
    pivot: [f32; 2],
}

fn each(make: impl Fn(usize) -> f32) -> [f32; 2] {
    [make(0), make(1)]
}

fn are_close(a: f32, b: f32) -> bool {
    const LAST_DIGITS: u32 = 10;
    let have_one_sign = a.is_sign_negative() == b.is_sign_negative();
    let are_zero = a.abs().to_bits() == 0 && b.abs().to_bits() == 0;
    are_zero || have_one_sign && a.to_bits().abs_diff(b.to_bits()) <= LAST_DIGITS
}

pub(super) fn are_alike(a: Vec2, b: Vec2) -> bool {
    are_close(a.x, b.x) && are_close(a.y, b.y)
}

impl RectTransform {
    pub fn without_a_parent(Frame { position, size, pivot, .. }: Frame) -> Self {
        Self { anchored_position: position, size_delta: size, pivot }
    }

    fn local_position(&self) -> [f32; 2] {
        each(|axis| {
            let before = self.size_delta[axis] * self.pivot[axis];
            before + (self.anchored_position[axis] - before)
        })
    }

    /// The engine works out the anchors from a place and the place from the anchors again, so it ends a little beside.
    pub fn set_local_position(&mut self, to: [f32; 2]) -> [f32; 2] {
        let from = self.local_position();
        let anchored = each(|axis| (to[axis] + self.anchored_position[axis]) - from[axis]);
        if (0..2).all(|axis| are_close(anchored[axis], self.anchored_position[axis])) {
            return to;
        }
        self.anchored_position = anchored;
        self.local_position()
    }

    fn rest_of_the_pivot(&self) -> [f32; 2] {
        self.pivot.map(|share| 1.0 - share)
    }

    fn offset_min(&self) -> [f32; 2] {
        let before = each(|axis| self.size_delta[axis] * self.pivot[axis]);
        each(|axis| self.anchored_position[axis] - before[axis])
    }

    fn offset_max(&self) -> [f32; 2] {
        let rest = self.rest_of_the_pivot();
        let behind = each(|axis| self.size_delta[axis] * rest[axis]);
        each(|axis| self.anchored_position[axis] + behind[axis])
    }

    fn set_offset_min(&mut self, to: [f32; 2]) {
        let (from, rest) = (self.offset_min(), self.rest_of_the_pivot());
        for axis in 0..2 {
            let by = to[axis] - from[axis];
            self.size_delta[axis] -= by;
            self.anchored_position[axis] += by * rest[axis];
        }
    }

    fn set_offset_max(&mut self, to: [f32; 2]) {
        let from = self.offset_max();
        for axis in 0..2 {
            let by = to[axis] - from[axis];
            self.size_delta[axis] += by;
            self.anchored_position[axis] += by * self.pivot[axis];
        }
    }

    fn set_rect_width(&mut self, size: [f32; 2], new_size: [f32; 2]) {
        let by = each(|axis| new_size[axis] - size[axis]);
        let min = self.offset_min();
        let before = each(|axis| (f64::from(by[axis]) * f64::from(self.pivot[axis])) as f32);
        self.set_offset_min(each(|axis| min[axis] - before[axis]));
        let max = self.offset_max();
        let behind = each(|axis| (f64::from(by[axis]) * (1.0 - f64::from(self.pivot[axis]))) as f32);
        self.set_offset_max(each(|axis| max[axis] + behind[axis]));
    }
}

impl Board {
    fn above(&self, element: usize) -> Laid {
        self.screen.elements[element].parent.map_or_else(Laid::default, |parent| self.lay_alone(parent))
    }

    pub fn move_to(&mut self, element: usize, [x, y, z]: [f32; 3]) {
        let above = self.above(element);
        let to = Vec3::from_array(above.branch.inverse_point(math::vec3(x, y, z)).to_array());
        self.states[element].rect.position = to;
        self.put_in(&above, element, to.truncate());
    }

    fn put_in(&mut self, above: &Laid, element: usize, to: Vec2) {
        let (_, from) = self.size_and_place(element, Some(above.low_and_size()));
        let rect = &mut self.states[element].rect;
        let anchored = (to + rect.anchored) - from;
        self.places_of_the_file[element] = if are_alike(anchored, rect.anchored) {
            Some([from, to])
        } else {
            rect.anchored = anchored;
            None
        };
        self.changes += 1;
    }

    pub(super) fn local_position(&self, element: usize) -> Vec2 {
        let (_, from_the_anchors) = self.size_and_place(element, Some(self.above(element).low_and_size()));
        let stored = self.places_of_the_file[element].filter(|[anchors, _]| *anchors == from_the_anchors);
        stored.map_or(from_the_anchors, |[_, stored]| stored)
    }

    pub(super) fn set_local_position(&mut self, element: usize, to: Vec2) {
        self.put_in(&self.above(element), element, to);
    }

    pub fn corners(&self, element: usize) -> [Vec3; 4] {
        self.lay_alone(element).corners()
    }

    pub fn cover(&mut self, [width, height]: [f32; 2]) {
        const REFERENCE_HEIGHT: f32 = 1080.0;
        let rect = &mut self.states[0].rect;
        let scale = height / REFERENCE_HEIGHT;
        (rect.size, rect.scale) = (Vec2::new(width, height) / scale, Vec3::splat(scale));
        rect.position = Vec2::new(width, height).extend(0.0) / 2.0;
    }

    pub fn width(&self, element: usize) -> f32 {
        self.size_and_place(element, Some(self.above(element).low_and_size())).0.x
    }

    pub fn set_rect_width(&mut self, element: usize, width: f32) {
        let (size, _) = self.size_and_place(element, Some(self.above(element).low_and_size()));
        let pivot = self.screen.elements[element].frame.unwrap_or_default().pivot;
        let rect = &mut self.states[element].rect;
        let mut own = RectTransform { anchored_position: rect.anchored.into(), size_delta: rect.size.into(), pivot };
        own.set_rect_width(size.into(), [width, size.y]);
        (rect.anchored, rect.size) = (Vec2::from(own.anchored_position), Vec2::from(own.size_delta));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Frame, Screen};

    use super::{Board, RectTransform};
    use crate::answers::compare;
    use crate::invented_screen::element;

    #[test]
    fn a_panel_takes_a_new_size_around_its_pivot() {
        compare("ObjectExtensions.SetRectWidth", |dice, told| {
            dice.roll(1_000_000);
            let anchored_position = [dice.roll(33) as f32 - 16.0, dice.roll(33) as f32 / 3.0];
            let mut size = || [dice.roll(90) as f32 / 7.0, dice.roll(90) as f32 / 3.0];
            let (size_delta, new_size) = (size(), size());
            let mut own = RectTransform { anchored_position, size_delta, pivot: [0.5, 0.5] };
            own.set_rect_width(size_delta, new_size);
            let parts = [own.anchored_position, own.size_delta].concat().into_iter();
            told.say(parts.map(|part| format!("{:08x}", part.to_bits())).collect::<Vec<_>>().join(" "));
        });
    }

    #[test]
    fn what_is_moved_stands_there_and_goes_on_with_what_it_hangs_from() {
        let frame = |position, size| Some(Frame { anchors: [[0.0; 2], [1.0; 2]], position, size, pivot: [0.5; 2] });
        let mut elements = vec![element(None, "page"), element(Some(0), "line")];
        (elements[0].frame, elements[0].scale) = (frame([0.0; 2], [100.0; 2]), [0.5; 3]);
        elements[1].frame = frame([3.0, 7.0], [-20.0, -96.0]);
        let mut board = Board::with(Screen { elements, ..Screen::default() }, &[], HashMap::new());
        board.move_to(1, [12.0, -3.0, 0.25]);
        board.set_rect_width(1, 31.0);
        assert_eq!((board.world_position(1).to_array(), board.width(1)), ([12.0, -3.0, 0.25], 31.0));
        board.scale(0, glam::Vec3::ONE);
        assert_eq!(board.world_position(1).to_array(), [24.0, -6.0, 0.5]);
    }
}
