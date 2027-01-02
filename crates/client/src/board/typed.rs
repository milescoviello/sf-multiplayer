use std::collections::BTreeSet;
use std::ops::Range;

use glam::Vec2;
use sf_game::tmp_input_field::{MouseOverTheText, TmpInputField, Viewport};
use sf_game::tmp_text_utilities::LineOfText;
use sf_level_editor::scene::Ray;
use sf_maps::draw::Label;
use sf_physics::math;

use super::{Board, quad};
use crate::letters::{Corner, characters_of_a_line, place_of_a_letter};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Typed {
    pub element: usize,
    pub scrolled: f32,
    caret: Option<usize>,
    selection: Range<usize>,
    selection_color: [f32; 4],
}

impl Typed {
    pub fn with_number(self, now: impl Fn(usize) -> Option<usize>) -> Option<Self> {
        Some(Self { element: now(self.element)?, ..self })
    }
}

impl Board {
    pub fn letters_of(&self, element: usize) -> BTreeSet<char> {
        let label = self.screen.elements[element].label.as_ref();
        label.map_or_else(BTreeSet::new, |label| self.fonts[label.font].glyphs.keys().copied().collect())
    }

    pub fn type_text(&mut self, element: usize, field: &mut TmpInputField, selection_color: [f32; 4]) {
        self.write_text(element, &field.text);
        if field.is_focused() {
            self.follow_the_caret(element, field);
        }
        let selection = if field.is_focused() { field.selection() } else { 0..0 };
        let [caret, ..] = field.positions();
        let caret = (field.is_focused() && field.is_caret_visible() && selection.is_empty()).then_some(caret);
        let typed = Some(Typed { element, scrolled: field.anchored_x(), caret, selection, selection_color });
        if self.typed != typed {
            self.typed = typed;
            self.changes += 1;
        }
    }

    fn follow_the_caret(&self, element: usize, field: &mut TmpInputField) {
        let own = &self.screen.elements[element];
        let (Some(label), Some(above)) = (&own.label, own.parent.map(|parent| self.lay_alone(parent))) else { return };
        let rect = self.lay_alone(element).rect;
        let [left_margin, _, right_margin, _] = label.margins;
        let viewport = Viewport { x_min: above.rect[0].x, x_max: above.rect[1].x, left_margin, right_margin };
        let font = &self.fonts[label.font];
        field.follow_the_caret(&viewport, |letter| place_of_a_letter(font, label, rect, letter)[0].x);
    }

    pub fn with_the_line_under(&self, element: usize, mouse: Ray, act: impl FnOnce(&LineOfText<'_>, math::Vec3)) {
        let laid = self.lay_alone(element);
        let Some(label) = &self.screen.elements[element].label else { return };
        let transform_point = |[x, y]: [f32; 2]| laid.branch.point(math::vec3(x, y, 0.0));
        let letters = characters_of_a_line(&self.fonts[label.font], label, laid.rect);
        act(&LineOfText { letters, transform_point: &transform_point }, Self::world_point(&laid.branch, mouse));
    }

    pub fn mouse_beside(&self, element: usize, mouse: Ray, time: f32) -> Option<MouseOverTheText> {
        let around = self.screen.elements[element].parent?;
        let ([low, high], at) = (self.lay_alone(around).rect, self.local_point(around, mouse));
        let is_inside = at.cmpge(low).all() && at.cmplt(high).all();
        Some(MouseOverTheText { x: at.x, x_min: low.x, x_max: high.x, is_inside, time })
    }

    pub(super) fn under_the_letters(
        &self,
        element: usize,
        label: &Label,
        rect: [Vec2; 2],
    ) -> Option<([f32; 4], [Corner; 4])> {
        const CARET_WIDTH: Vec2 = Vec2::X;
        let typed = self.typed.as_ref().filter(|typed| typed.element == element)?;
        let place = |letter: usize| place_of_a_letter(&self.fonts[label.font], label, rect, letter);
        let whole = [Vec2::ZERO, Vec2::ONE];
        if let Some(caret) = typed.caret {
            let [low, high] = place(caret);
            return Some((label.color, quad([low, high + CARET_WIDTH], whole)));
        }
        let Range { start, end } = typed.selection.clone();
        (start < end).then(|| (typed.selection_color, quad([place(start)[0], place(end)[1]], whole)))
    }
}
