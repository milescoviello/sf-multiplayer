use sf_physics::math::Vec3;
use sf_unused_scripts::text_examples::label::Label;
use sf_unused_scripts::text_examples::pointer::Pointer;
use sf_unused_scripts::text_examples::text_event_check::Selection;
use sf_unused_scripts::text_examples::text_event_handler::{Canvas, TextEventHandler, camera_of};
use sf_unused_scripts::text_examples::text_selector_a::TextSelectorA;
use sf_unused_scripts::text_examples::text_selector_b::{Popup, TextSelectorB};

use crate::answers::{compare, yes};
use crate::dice::Dice;
use crate::library::{Library, Stage, a_label, at, lay_out, spot, tell_the_shapes};

struct Finger {
    is_over: bool,
    character: Option<usize>,
    word: Option<usize>,
    line: Option<usize>,
    link: Option<usize>,
    on_the_plane: Vec3,
    holds_shift: bool,
}

impl Finger {
    fn point(dice: &mut Dice, label: &Label) -> Self {
        let holds_shift = dice.chance();
        if holds_shift {
            dice.chance();
        }
        let is_over = !dice.one_in(5);
        let counts = [label.info.character_count, label.info.word_count, label.info.links.len()];
        let [character, word, link] = counts.map(|count| (dice.roll(count as u32 + 1) as usize).checked_sub(1));
        Self { is_over, character, word, line: None, link, on_the_plane: spot(dice), holds_shift }
    }
}

impl Pointer for Finger {
    fn is_over(&self, _: &Label) -> bool {
        self.is_over
    }

    fn visible_character(&self, _: &Label) -> Option<usize> {
        self.character
    }

    fn word(&self, _: &Label) -> Option<usize> {
        self.word
    }

    fn line(&self, _: &Label) -> Option<usize> {
        self.line
    }

    fn link(&self, _: &Label) -> Option<usize> {
        self.link
    }

    fn on_the_plane_of(&self, _: &Label) -> Vec3 {
        self.on_the_plane
    }

    fn holds_shift(&self) -> bool {
        self.holds_shift
    }
}

#[test]
fn letters_words_and_links_under_the_pointer_are_picked_as_in_the_game() {
    compare("TMPro.Examples.TMP_TextSelector_A", |dice, answers| {
        let mut stage = Stage::begin(dice);
        let mut label = a_label();
        let mut own = TextSelectorA::awake(&mut label, &mut Library(dice));
        for _ in 0..12 {
            let finger = Finger::point(dice, &label);
            let outcome = own.late_update(&mut label, &finger, &mut stage);
            if let Some(log) = outcome.log {
                answers.say(format_args!("logs {log}"));
            }
            if outcome.has_failed {
                answers.ask("picks", None);
            }
            if dice.one_in(4) {
                answers.say(format_args!("logs {}", own.on_pointer_enter()));
            }
            if dice.one_in(4) {
                answers.say(format_args!("logs {}", own.on_pointer_exit()));
            }
            answers.say(yes(own.is_hovering_object()));
            tell_the_shapes(answers, &label);
        }
    });
    compare("TMPro.Examples.TMP_TextSelector_B", |dice, answers| {
        Stage::begin(dice);
        dice.chance();
        let mut label = a_label();
        lay_out(dice, &mut label);
        let mut own = TextSelectorB::awake(Popup { is_active: true, ..Popup::default() });
        own.on_enable();
        TextSelectorB::on_text_changed(&mut label, true);
        answers.say("canvas popup(Clone)");
        for _ in 0..14 {
            let finger = Finger::point(dice, &label);
            if dice.one_in(6) {
                TextSelectorB::on_text_changed(&mut label, dice.chance());
            }
            if !dice.one_in(3) {
                own.on_pointer_enter();
            }
            if dice.one_in(6) {
                own.on_pointer_exit();
            }
            own.late_update(&mut label, &finger);
            let popup = own.popup.clone().expect("the popup stays");
            answers.say(format_args!("{} {} {}", yes(popup.is_active), at(popup.position), popup.text));
            tell_the_shapes(answers, &label);
        }
        own.on_disable();
        assert!(!own.listens());
    });
}

#[test]
fn what_lies_under_the_pointer_is_told_as_in_the_game() {
    compare("TMPro.TMP_TextEventHandler", |dice, answers| {
        Stage::begin(dice);
        let is_on_a_canvas = dice.chance();
        let has_a_canvas = !dice.one_in(3);
        let world_camera = dice.chance().then_some("the canvas's eye");
        let mut label = a_label();
        lay_out(dice, &mut label);
        for line in &mut label.info.lines {
            line.character_count += if dice.one_in(6) { 4 } else { 0 };
        }
        let canvas = has_a_canvas.then_some(Canvas { is_an_overlay: world_camera.is_none(), world_camera });
        let camera = camera_of(is_on_a_canvas, canvas, Some(world_camera.unwrap_or("eye")));
        let mut own = TextEventHandler::default();
        for _ in 0..12 {
            let mut finger = Finger::point(dice, &label);
            finger.line = (dice.roll(label.info.line_count as u32 + 1) as usize).checked_sub(1);
            let found = own.late_update(&label, &finger);
            for selection in found.told {
                answers.say(match selection {
                    Selection::Character { character, index } => format!("letter {character} {index}"),
                    Selection::Word { word: text, first_character_index: at, length } => {
                        format!("word {text} {at} {length}")
                    }
                    Selection::Line { text, first_character_index: at, length } => format!("line {text} {at} {length}"),
                    Selection::Link { id, text, index } => format!("link {id} {text} {index}"),
                });
            }
            if found.has_failed {
                answers.ask("this", None);
            }
            answers.say(format_args!("seen by {}", camera.unwrap_or("nothing")));
        }
    });
}
