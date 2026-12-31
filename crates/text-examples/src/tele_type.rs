use crate::engine::Wait;
use crate::label::{Alignment, Label, Layout};

const LABEL_01: &str = "Example <sprite=2> of using <sprite=7> <#ffa000>Graphics Inline</color> <sprite=5> with Text in <font=\"Bangers SDF\" material=\"Bangers SDF - Drop Shadow\">TextMesh<#40a0ff>Pro</color></font><sprite=0> and Unity<sprite=1>";
const LABEL_02: &str = "Example <sprite=2> of using <sprite=7> <#ffa000>Graphics Inline</color> <sprite=5> with Text in <font=\"Bangers SDF\" material=\"Bangers SDF - Drop Shadow\">TextMesh<#40a0ff>Pro</color></font><sprite=0> and Unity<sprite=2>";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Next {
    #[default]
    Letter,
    OtherText,
    FirstText,
    Begin,
}

#[derive(Clone, Debug, Default)]
pub struct TeleType {
    counter: usize,
    total_visible_characters: usize,
    next: Next,
}

impl TeleType {
    pub fn awake(label: &mut Label) {
        label.set_text(LABEL_01);
        label.enable_word_wrapping = true;
        label.alignment = Alignment::Top;
    }

    pub fn start(&mut self, label: &mut Label, layout: &mut impl Layout) -> Wait {
        layout.force_mesh_update(label);
        *self = Self { total_visible_characters: label.info.character_count, ..Self::default() };
        self.go_on(label)
    }

    pub fn go_on(&mut self, label: &mut Label) -> Wait {
        const PAUSE: Wait = Wait::Seconds(1.0);
        match self.next {
            Next::Letter => {
                let visible = self.counter % (self.total_visible_characters + 1);
                label.max_visible_characters = visible;
                if visible >= self.total_visible_characters {
                    self.next = Next::OtherText;
                    return PAUSE;
                }
            }
            Next::OtherText => {
                label.set_text(LABEL_02);
                self.next = Next::FirstText;
                return PAUSE;
            }
            Next::FirstText => {
                label.set_text(LABEL_01);
                self.next = Next::Begin;
                return PAUSE;
            }
            Next::Begin => self.next = Next::Letter,
        }
        self.counter += 1;
        Wait::Seconds(0.05)
    }
}
