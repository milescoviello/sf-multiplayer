use sf_physics::math::Vec3;

use super::TmpInputField;
use crate::tmp_text_utilities::{CaretPosition, LineOfText};

const DOUBLE_CLICK_DELAY: f32 = 0.5;

#[derive(Clone, Copy, Debug)]
pub struct MouseOverTheText {
    pub x: f32,
    pub x_min: f32,
    pub x_max: f32,
    pub is_inside: bool,
    pub time: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Drag {
    goes_on: bool,
    is_out_of_bounds: bool,
    moves_again_at: Option<f32>,
}

impl TmpInputField {
    fn string_index_under(&self, line: &LineOfText<'_>, position: Vec3) -> usize {
        let (letter, side) = line.get_cursor_index_from_position(position);
        self.string_index_at(letter) + usize::from(side == CaretPosition::Right)
    }

    pub fn on_pointer_down(&mut self, line: &LineOfText<'_>, position: Vec3, shift: bool) {
        let is_a_double_click = self.click_start_time + DOUBLE_CLICK_DELAY > self.unscaled_time;
        self.click_start_time = self.unscaled_time;
        if self.allow_input || !self.on_focus_select_all {
            self.string_select_position = self.string_index_under(line, position);
            if !shift {
                self.string_position = self.string_select_position;
            }
            if is_a_double_click {
                self.select_the_word(line, position);
            } else {
                self.caret_position = self.caret_at(self.string_position);
                self.caret_select_position = self.caret_position;
            }
        }
        self.update_label();
    }

    fn select_the_word(&mut self, line: &LineOfText<'_>, position: Vec3) {
        if let Some(word) = line.find_intersecting_word(position) {
            (self.caret_position, self.caret_select_position) = (word.start, word.end);
            self.string_position = self.string_index_at(word.start);
            self.string_select_position = self.string_index_at(word.end);
        } else {
            self.caret_position = self.caret_at(self.string_position);
            self.string_select_position += 1;
            self.caret_select_position = self.caret_at(self.string_select_position);
        }
    }

    pub fn on_begin_drag(&mut self) {
        self.drag.goes_on = true;
    }

    pub fn on_drag(&mut self, line: &LineOfText<'_>, position: Vec3, mouse: &MouseOverTheText) {
        self.string_select_position = self.string_index_under(line, position);
        self.caret_select_position = self.caret_at(self.string_select_position);
        self.is_geometry_dirty = true;
        self.drag.is_out_of_bounds = !mouse.is_inside;
        if !mouse.is_inside && self.drag.moves_again_at.is_none() {
            self.mouse_drag_outside_rect(mouse);
        }
    }

    pub fn on_end_drag(&mut self) {
        self.drag.goes_on = false;
    }

    pub fn go_on_dragging(&mut self, mouse: &MouseOverTheText) {
        if self.drag.moves_again_at.is_some_and(|own| mouse.time >= own) {
            self.mouse_drag_outside_rect(mouse);
        }
    }

    fn mouse_drag_outside_rect(&mut self, mouse: &MouseOverTheText) {
        const SECONDS_TO_THE_NEXT_LETTER: f32 = 0.05;
        if !self.drag.goes_on || !self.drag.is_out_of_bounds {
            self.drag.moves_again_at = None;
            return;
        }
        if mouse.x < mouse.x_min {
            self.move_left(true, false);
        } else if mouse.x > mouse.x_max {
            self.move_right(true, false);
        }
        self.update_label();
        self.drag.moves_again_at = Some(mouse.time + SECONDS_TO_THE_NEXT_LETTER);
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Vec3, vec3};

    use super::{MouseOverTheText, TmpInputField};
    use crate::tmp_text_utilities::{CharacterInfo, LineOfText, ZERO_WIDTH_SPACE};

    const TEXT: &str = "my first map";

    fn line() -> LineOfText<'static> {
        let letter = |(at, character): (usize, char)| CharacterInfo {
            character,
            bottom_left: [at as f32, 0.0],
            top_right: [at as f32 + 1.0, 1.0],
            ascender: 1.0,
            descender: 0.0,
        };
        let letters = TEXT.chars().chain([ZERO_WIDTH_SPACE]).enumerate().map(letter);
        LineOfText { letters: letters.collect(), transform_point: &|[x, y]| vec3(x, y, 0.0) }
    }

    fn at(x: f32) -> Vec3 {
        vec3(x, 0.5, 0.0)
    }

    fn focused() -> TmpInputField {
        let mut own = TmpInputField { on_focus_select_all: true, ..TmpInputField::default() };
        own.set_text(TEXT);
        own.end_of_frame();
        own.select();
        own.late_update();
        own
    }

    #[test]
    fn a_click_puts_the_caret_between_two_letters_and_a_second_one_selects_the_word() {
        let mut own = focused();
        assert_eq!(own.selection(), 0..12);
        own.on_update_selected(1.0);
        own.on_pointer_down(&line(), at(4.2), false);
        assert_eq!(own.positions(), [4; 4]);
        own.on_update_selected(1.3);
        own.on_pointer_down(&line(), at(4.2), false);
        assert_eq!(own.positions(), [3, 8, 3, 8]);
        own.on_update_selected(3.0);
        own.on_pointer_down(&line(), at(11.0), true);
        assert_eq!(own.selection(), 3..11);
    }

    #[test]
    fn the_first_click_only_selects_everything() {
        let mut own = TmpInputField { on_focus_select_all: true, ..TmpInputField::default() };
        own.set_text(TEXT);
        own.select();
        own.on_pointer_down(&line(), at(4.2), false);
        own.late_update();
        assert_eq!(own.selection(), 0..12);
    }

    #[test]
    fn a_drag_selects_and_goes_on_letter_by_letter_outside_of_the_field() {
        let mut own = focused();
        own.on_update_selected(1.0);
        own.on_pointer_down(&line(), at(2.1), false);
        own.on_begin_drag();
        let mouse = |x: f32, time: f32| MouseOverTheText { x, x_min: 0.0, x_max: 8.0, is_inside: x < 8.0, time };
        own.on_drag(&line(), at(5.9), &mouse(5.9, 1.0));
        assert_eq!(own.selection(), 2..6);
        own.on_drag(&line(), at(8.1), &mouse(8.1, 1.0));
        assert_eq!(own.selection(), 2..9);
        own.go_on_dragging(&mouse(8.1, 1.04));
        assert_eq!(own.selection(), 2..9);
        own.go_on_dragging(&mouse(8.1, 1.06));
        assert_eq!(own.selection(), 2..10);
        own.on_end_drag();
        own.go_on_dragging(&mouse(8.1, 1.2));
        assert_eq!(own.selection(), 2..10);
    }
}
