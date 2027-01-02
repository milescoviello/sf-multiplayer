use sf_game::tmp_input_field::{KeyEvent, TmpInputField};
use sf_level_editor::scene::{Ray, Thing};
use sf_maps::draw::EventTriggerType;

use crate::board::Board;

const SELECTION_COLOR: [f32; 4] = [0.658_823_55, 0.807_843_15, 1.0, 0.752_941_2];

pub struct NameField {
    pub thing: Thing,
    pub field: TmpInputField,
    text: Thing,
    placeholder: Thing,
    hint: String,
    pub shift_is_held: bool,
    pub time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Stays,
    Comes,
    Goes,
}

impl NameField {
    pub fn new(thing: Thing, [text, placeholder]: [Thing; 2]) -> Self {
        let mut field = TmpInputField::default();
        field.on_focus_select_all = true;
        Self { thing, field, text, placeholder, hint: String::new(), shift_is_held: false, time: 0.0 }
    }

    pub fn take_the_keys(&mut self, events: Vec<KeyEvent>, unscaled_time: f32) {
        self.field.events = events;
        self.field.on_update_selected(unscaled_time);
    }

    pub fn follow_the_selection(&mut self, is_selected: bool) -> Focus {
        match (self.field.is_selected(), is_selected) {
            (false, true) => {
                self.field.select();
                Focus::Comes
            }
            (true, false) => {
                self.field.deselect();
                Focus::Goes
            }
            _ => Focus::Stays,
        }
    }

    pub fn select_letters(&mut self, event: EventTriggerType, mouse: Ray, (board, text): (&Board, Option<usize>)) {
        let (Some(text), field) = (text, &mut self.field) else { return };
        let Some(beside) = board.mouse_beside(text, mouse, self.time) else { return };
        match event {
            EventTriggerType::BeginDrag => field.on_begin_drag(),
            EventTriggerType::EndDrag => field.on_end_drag(),
            EventTriggerType::Drag => {
                board.with_the_line_under(text, mouse, |line, at| field.on_drag(line, at, &beside));
            }
            _ => {
                let shift = self.shift_is_held;
                board.with_the_line_under(text, mouse, |line, at| field.on_pointer_down(line, at, shift));
            }
        }
    }

    pub fn go_on_dragging(&mut self, mouse: Ray, board: &Board, text: Option<usize>) {
        if let Some(beside) = text.and_then(|text| board.mouse_beside(text, mouse, self.time)) {
            self.field.go_on_dragging(&beside);
        }
    }

    pub fn text(&self) -> Thing {
        self.text
    }

    pub fn late_update(&mut self) {
        self.field.go_on_blinking();
        self.field.late_update();
        self.field.end_of_frame();
    }

    pub fn show(&mut self, board: &mut Board, element_of: impl Fn(Thing) -> Option<usize>) {
        let (Some(text), Some(placeholder)) = (element_of(self.text), element_of(self.placeholder)) else { return };
        if self.hint.is_empty() {
            self.hint = board.label(placeholder).map(|label| label.text.clone()).unwrap_or_default();
            self.field.letters_of_the_font = board.letters_of(text);
        }
        board.write_text(placeholder, if self.field.text.is_empty() { &self.hint } else { "" });
        board.type_text(text, &mut self.field, SELECTION_COLOR);
    }
}
