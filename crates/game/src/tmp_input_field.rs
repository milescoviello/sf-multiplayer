use std::collections::BTreeSet;
use std::ops::Range;

use sf_incontrol::KeyCode;

mod pointer;

use pointer::Drag;
pub use pointer::MouseOverTheText;

const SEPARATORS: [char; 6] = [' ', '.', ',', '\t', '\r', '\n'];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyEvent {
    pub key_code: Option<KeyCode>,
    pub character: Option<char>,
    pub modifiers: EventModifiers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OutOfRange;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditState {
    Continue,
    Finish,
}

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub x_min: f32,
    pub x_max: f32,
    pub left_margin: f32,
    pub right_margin: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TmpInputField {
    pub text: String,
    pub clipboard: String,
    pub letters_of_the_font: BTreeSet<char>,
    pub events: Vec<KeyEvent>,
    pub on_focus_select_all: bool,
    is_selected: bool,
    allow_input: bool,
    should_activate_next_update: bool,
    was_canceled: bool,
    is_select_all: bool,
    is_last_key_backspace: bool,
    original_text: String,
    string_position: usize,
    string_select_position: usize,
    caret_position: usize,
    caret_select_position: usize,
    text_laid_out: String,
    letters_laid_out: usize,
    is_caret_visible: bool,
    is_blinking: bool,
    is_geometry_dirty: bool,
    is_drawn_anew: bool,
    blink_start_time: f32,
    unscaled_time: f32,
    last_caret_x: f32,
    anchored_x: f32,
    click_start_time: f32,
    drag: Drag,
}

impl TmpInputField {
    pub fn is_selected(&self) -> bool {
        self.is_selected
    }

    pub fn is_focused(&self) -> bool {
        self.allow_input
    }

    pub fn positions(&self) -> [usize; 4] {
        [self.string_position, self.string_select_position, self.caret_position, self.caret_select_position]
    }

    pub fn anchored_x(&self) -> f32 {
        self.anchored_x
    }

    pub fn selection(&self) -> Range<usize> {
        let [from, to] = [self.string_position, self.string_select_position];
        from.min(to)..from.max(to)
    }

    pub fn is_caret_visible(&self) -> bool {
        self.is_caret_visible
    }

    pub fn select(&mut self) {
        if !std::mem::replace(&mut self.is_selected, true) {
            self.should_activate_next_update = true;
        }
    }

    pub fn deselect(&mut self) {
        if std::mem::take(&mut self.is_selected) {
            self.deactivate_input_field();
        }
    }

    fn deactivate_input_field(&mut self) {
        if !std::mem::take(&mut self.allow_input) {
            return;
        }
        if self.was_canceled {
            let original_text = self.original_text.clone();
            self.set_text(&original_text);
        }
        (self.string_position, self.string_select_position) = (0, 0);
        (self.caret_position, self.caret_select_position) = (0, 0);
        self.anchored_x = 0.0;
    }

    pub fn activate(&mut self) {
        self.should_activate_next_update = true;
    }

    fn activate_input_field_internal(&mut self) {
        if self.on_focus_select_all {
            self.select_all();
        }
        (self.is_selected, self.allow_input, self.was_canceled) = (true, true, false);
        self.original_text.clone_from(&self.text);
        self.set_caret_visible();
        self.update_label();
    }

    fn set_caret_visible(&mut self) {
        if self.allow_input {
            (self.is_blinking, self.is_caret_visible, self.blink_start_time) = (true, true, self.unscaled_time);
        }
    }

    fn update_label(&mut self) {
        if !self.text.is_empty() {
            self.set_caret_visible();
        }
        self.is_geometry_dirty = true;
    }

    pub fn on_update_selected(&mut self, unscaled_time: f32) {
        self.unscaled_time = unscaled_time;
        let events = std::mem::take(&mut self.events);
        if !self.is_selected || !self.allow_input || events.is_empty() {
            return;
        }
        for event in events {
            match self.key_pressed(&event) {
                Ok(EditState::Continue) => {}
                Ok(EditState::Finish) => {
                    self.deactivate_input_field();
                    break;
                }
                Err(OutOfRange) => return,
            }
        }
        self.update_label();
    }

    pub fn go_on_blinking(&mut self) {
        const BLINKS_PER_SECOND: f32 = 0.85;
        const PERIOD: f64 = (1.0 / BLINKS_PER_SECOND) as f64;
        let seconds = f64::from(self.unscaled_time) - f64::from(self.blink_start_time);
        let is_visible = seconds % PERIOD < PERIOD / 2.0;
        if self.is_blinking && self.is_caret_visible != is_visible {
            self.is_caret_visible = is_visible;
            self.is_geometry_dirty |= !self.has_selection();
        }
    }

    pub fn late_update(&mut self) {
        if std::mem::take(&mut self.should_activate_next_update) && !self.allow_input {
            self.activate_input_field_internal();
        }
    }

    /// The label is laid out when the frame is drawn, and only then the caret goes where the letters of the frame have put
    /// it. After Home and End the other end of a selection stays behind.
    pub fn end_of_frame(&mut self) {
        let is_laid_out = self.text != self.text_laid_out;
        if is_laid_out {
            self.text_laid_out.clone_from(&self.text);
            self.letters_laid_out = self.length();
        }
        self.is_drawn_anew = std::mem::take(&mut self.is_geometry_dirty) && self.allow_input;
        if is_laid_out || self.is_drawn_anew && (self.has_selection() || self.is_caret_visible) {
            self.caret_position = self.caret_at(self.string_position);
        }
        if is_laid_out || self.is_drawn_anew && self.has_selection() {
            self.caret_select_position = self.caret_at(self.string_select_position);
        }
    }

    pub fn follow_the_caret(&mut self, viewport: &Viewport, origin_of: impl Fn(usize) -> f32) {
        const SAME_PLACE: f32 = 1e-10;
        if !self.is_drawn_anew {
            return;
        }
        let ends = [0, self.letters_laid_out].map(&origin_of);
        if self.has_selection() {
            self.adjust_relative_to_viewport(viewport, origin_of(self.caret_select_position), ends);
        } else if self.is_caret_visible {
            let caret_x = origin_of(self.caret_position);
            let moved_by = caret_x - std::mem::replace(&mut self.last_caret_x, caret_x);
            if moved_by * moved_by >= SAME_PLACE {
                self.adjust_relative_to_viewport(viewport, caret_x, ends);
            }
        }
    }

    fn adjust_relative_to_viewport(&mut self, viewport: &Viewport, start_x: f32, [first_x, last_x]: [f32; 2]) {
        const CARET_WIDTH: f64 = 1.0;
        const NEARLY: f64 = 0.0001_f32 as f64;
        let [x_min, x_max, left_margin, right_margin] =
            [viewport.x_min, viewport.x_max, viewport.left_margin, viewport.right_margin].map(f64::from);
        let start_x = f64::from(start_x);
        let too_far_right = x_max - (f64::from(self.anchored_x) + start_x + right_margin + CARET_WIDTH);
        self.anchored_x += (too_far_right as f32).min(0.0);
        let too_far_left = f64::from(self.anchored_x) + start_x - left_margin - x_min;
        self.anchored_x -= (too_far_left as f32).min(0.0);
        if !std::mem::take(&mut self.is_last_key_backspace) {
            return;
        }
        let anchored_x = f64::from(self.anchored_x);
        let first = anchored_x + f64::from(first_x) - left_margin;
        let last = anchored_x + f64::from(last_x) + right_margin;
        let room_before_the_first = (x_min - first) as f32;
        if anchored_x + start_x <= x_min + NEARLY {
            if first < x_min {
                self.anchored_x += (((x_max - x_min) / 2.0) as f32).min(room_before_the_first);
            }
        } else if last < x_max && first < x_min {
            self.anchored_x += ((x_max - last) as f32).min(room_before_the_first);
        }
    }

    pub fn set_text(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        text.clone_into(&mut self.text);
        let letters = self.length();
        if self.string_position > letters {
            (self.string_position, self.string_select_position) = (letters, letters);
        }
        self.update_label();
    }

    fn length(&self) -> usize {
        self.text.chars().count()
    }

    fn caret_at(&self, string_index: usize) -> usize {
        string_index.min(self.letters_laid_out)
    }

    fn string_index_at(&self, caret_position: usize) -> usize {
        caret_position.min(self.letters_laid_out).min(self.length())
    }

    fn key_pressed(&mut self, event: &KeyEvent) -> Result<EditState, OutOfRange> {
        let EventModifiers { shift, control, alt } = event.modifiers;
        let is_shortcut = control && !alt && !shift;
        match event.key_code {
            Some(KeyCode::Backspace) => self.backspace()?,
            Some(KeyCode::Delete) => self.forward_space()?,
            Some(KeyCode::Home) => self.move_in_the_line(0, shift),
            Some(KeyCode::End) => self.move_in_the_line(self.string_index_at(self.letters_laid_out), shift),
            Some(KeyCode::A) if is_shortcut => self.select_all(),
            Some(KeyCode::C) if is_shortcut => self.clipboard = self.get_selected_string(),
            Some(KeyCode::V) if is_shortcut => self.append(&self.clipboard.clone())?,
            Some(KeyCode::X) if is_shortcut => {
                self.clipboard = self.get_selected_string();
                self.delete()?;
                self.update_label();
            }
            Some(KeyCode::LeftArrow) => self.move_left(shift, control),
            Some(KeyCode::RightArrow) => self.move_right(shift, control),
            Some(KeyCode::UpArrow | KeyCode::PageUp) => self.move_to_a_line(0, shift),
            Some(KeyCode::DownArrow | KeyCode::PageDown) => self.move_to_a_line(self.letters_laid_out, shift),
            Some(KeyCode::Return | KeyCode::KeypadEnter) => return Ok(EditState::Finish),
            Some(KeyCode::Escape) => {
                self.was_canceled = true;
                return Ok(EditState::Finish);
            }
            _ => {
                if let Some(letter) = event.character.filter(|letter| self.letters_of_the_font.contains(letter)) {
                    self.insert(letter)?;
                }
            }
        }
        Ok(EditState::Continue)
    }

    fn has_selection(&self) -> bool {
        self.string_position != self.string_select_position
    }

    fn select_all(&mut self) {
        self.is_select_all = true;
        (self.string_position, self.string_select_position) = (self.length(), 0);
    }

    fn get_selected_string(&self) -> String {
        let selection = self.selection();
        self.text.chars().skip(selection.start).take(selection.len()).collect()
    }

    fn move_in_the_line(&mut self, string_index: usize, shift: bool) {
        self.string_select_position = string_index;
        if !shift {
            self.string_position = string_index;
        }
        self.update_label();
    }

    fn move_to_a_line(&mut self, caret_position: usize, shift: bool) {
        self.caret_select_position = caret_position;
        self.string_select_position = self.string_index_at(caret_position);
        if !shift {
            (self.caret_position, self.string_position) = (caret_position, self.string_select_position);
        }
    }

    fn move_to(&mut self, string_index: usize, shift: bool) {
        self.string_select_position = string_index;
        self.caret_select_position = self.caret_at(string_index);
        if !shift {
            (self.string_position, self.caret_position) = (string_index, self.caret_select_position);
        }
    }

    fn move_right(&mut self, shift: bool, ctrl: bool) {
        if self.has_selection() && !shift {
            return self.move_to(self.selection().end, false);
        }
        let next = self.string_index_at(self.caret_select_position + 1);
        self.move_to(if ctrl { self.find_next_word_begin() } else { next }, shift);
    }

    fn move_left(&mut self, shift: bool, ctrl: bool) {
        if self.has_selection() && !shift {
            return self.move_to(self.selection().start, false);
        }
        let previous = self.string_index_at(self.caret_select_position.saturating_sub(1));
        self.move_to(if ctrl { self.find_prev_word_begin() } else { previous }, shift);
    }

    fn find_next_word_begin(&self) -> usize {
        let from = self.string_select_position + 1;
        let next = self.text.chars().skip(from).position(|letter| SEPARATORS.contains(&letter));
        next.map_or(self.length(), |ahead| from + ahead + 1)
    }

    fn find_prev_word_begin(&self) -> usize {
        let Some(letters_before) = self.string_select_position.checked_sub(1) else { return 0 };
        let letters: Vec<char> = self.text.chars().take(letters_before).collect();
        letters.iter().rposition(|letter| SEPARATORS.contains(letter)).map_or(0, |at| at + 1)
    }

    fn remove(&mut self, letters: Range<usize>) -> Result<(), OutOfRange> {
        if letters.end > self.length() {
            return Err(OutOfRange);
        }
        self.text = self.text.chars().enumerate().filter(|(at, _)| !letters.contains(at)).map(|(_, own)| own).collect();
        Ok(())
    }

    fn delete(&mut self) -> Result<(), OutOfRange> {
        if !self.has_selection() {
            return Ok(());
        }
        if !self.is_select_all {
            self.string_position = self.string_index_at(self.caret_position);
            self.string_select_position = self.string_index_at(self.caret_select_position);
        }
        let selection = self.selection();
        self.remove(selection.clone())?;
        (self.string_position, self.string_select_position) = (selection.start, selection.start);
        if !std::mem::take(&mut self.is_select_all) {
            let caret_position = self.caret_position.min(self.caret_select_position);
            (self.caret_position, self.caret_select_position) = (caret_position, caret_position);
        }
        Ok(())
    }

    fn forward_space(&mut self) -> Result<(), OutOfRange> {
        if self.has_selection() {
            self.delete()?;
        } else if self.caret_position < self.letters_laid_out {
            let at = self.string_index_at(self.caret_position);
            (self.string_position, self.string_select_position) = (at, at);
            self.remove(at..at + 1)?;
        } else {
            return Ok(());
        }
        self.update_label();
        Ok(())
    }

    fn backspace(&mut self) -> Result<(), OutOfRange> {
        let had_a_selection = self.has_selection();
        if had_a_selection {
            self.delete()?;
        } else if let Some(before) = self.caret_position.checked_sub(1) {
            let at = before.min(self.letters_laid_out);
            self.remove(at..at + 1)?;
            (self.caret_position, self.caret_select_position) = (before, before);
            let at = self.string_index_at(before);
            (self.string_position, self.string_select_position) = (at, at);
        }
        self.is_last_key_backspace |= !had_a_selection;
        self.update_label();
        Ok(())
    }

    fn append(&mut self, input: &str) -> Result<(), OutOfRange> {
        let can_be_typed = |letter: &char| *letter >= ' ' || matches!(letter, '\t' | '\r' | '\n');
        input.chars().filter(can_be_typed).try_for_each(|letter| self.insert(letter))
    }

    fn insert(&mut self, letter: char) -> Result<(), OutOfRange> {
        self.delete()?;
        let at = self.text.char_indices().nth(self.string_position).map_or(self.text.len(), |(at, _)| at);
        self.text.insert(at, letter);
        self.string_position += 1;
        self.string_select_position = self.string_position;
        Ok(())
    }
}
