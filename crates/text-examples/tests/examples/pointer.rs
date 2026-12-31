use sf_physics::math::Vec3;
use sf_text_examples::label::Label;
use sf_text_examples::pointer::Pointer;
use sf_text_examples::text_selector_a::TextSelectorA;
use sf_text_examples::text_selector_b::{Popup, TextSelectorB};

use crate::answers::{compare, yes};
use crate::dice::Dice;
use crate::library::{Library, Stage, a_label, at, lay_out, spot, tell_the_shapes};

struct Finger {
    is_over: bool,
    character: Option<usize>,
    word: Option<usize>,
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
        Self { is_over, character, word, link, on_the_plane: spot(dice), holds_shift }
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
