use sf_game::tmp_input_field::{EventModifiers, KeyEvent, TmpInputField, Viewport};
use sf_incontrol::KeyCode;

use crate::answers::Answers;
use crate::dice::Dice;
use crate::level_selection::start;
use crate::{compare, yes};

const KEYS: [KeyCode; 16] = [
    KeyCode::Backspace,
    KeyCode::Delete,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::A,
    KeyCode::C,
    KeyCode::V,
    KeyCode::X,
    KeyCode::LeftArrow,
    KeyCode::RightArrow,
    KeyCode::UpArrow,
    KeyCode::DownArrow,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Return,
    KeyCode::Escape,
];
const NONE: EventModifiers = EventModifiers { shift: false, control: false, alt: false };
const HELD: [EventModifiers; 5] = [
    NONE,
    NONE,
    EventModifiers { shift: true, ..NONE },
    EventModifiers { control: true, ..NONE },
    EventModifiers { shift: true, control: true, alt: false },
];

const VIEWPORT: Viewport = Viewport { x_min: -32.0, x_max: 32.0, left_margin: 2.0, right_margin: 3.0 };
const WIDTH_OF_A_LETTER: f32 = 9.3;

fn pressed(dice: &mut Dice) -> KeyEvent {
    if dice.chance() {
        let character = Some(dice.of(&['a', 'b', ' ', '.', 'z', 'é']));
        return KeyEvent { character, ..KeyEvent::default() };
    }
    let key = dice.of(&KEYS);
    let character = match key {
        KeyCode::A => Some('a'),
        KeyCode::C => Some('c'),
        KeyCode::V => Some('v'),
        KeyCode::X => Some('x'),
        _ => None,
    };
    KeyEvent { key_code: Some(key), character, modifiers: dice.of(&HELD) }
}

fn say_how_it_stands(answers: &mut Answers, field: &TmpInputField) {
    let states = [field.is_focused(), field.is_selected(), field.is_caret_visible()].map(yes).join(" ");
    answers.say(format_args!("{states} {}", field.text));
    let [string, string_select, caret, caret_select] = field.positions();
    let anchored_x = field.anchored_x().to_bits();
    answers.say(format_args!("{string} {string_select} {caret} {caret_select} {anchored_x:08x}"));
}

#[test]
fn keys_edit_the_text_as_in_the_game() {
    compare("TMP_InputField", |dice, answers| {
        start(dice);
        let mut field = TmpInputField::default();
        field.clipboard = dice.of(&["", "ab c", "one\ntwo"]).to_owned();
        field.letters_of_the_font = (' '..'z').collect();
        let mut unscaled_time = 0.0;
        for _ in 0..120 {
            unscaled_time += dice.of(&[1.0, 4.0, 16.0]) / 64.0;
            field.events = dice.some(0, 2, |dice, _| pressed(dice));
            field.on_update_selected(unscaled_time);
            match dice.roll(12) {
                0..=2 => field.select(),
                3 if dice.one_in(4) => field.deselect(),
                4 if dice.one_in(4) => field.set_text(dice.of(&["", "hi", "a b.c ab"])),
                _ => {}
            }
            field.go_on_blinking();
            field.late_update();
            field.end_of_frame();
            field.follow_the_caret(&VIEWPORT, |letter| (letter as f64 * f64::from(WIDTH_OF_A_LETTER) - 30.0) as f32);
            say_how_it_stands(answers, &field);
        }
    });
}
