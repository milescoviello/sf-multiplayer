use crate::engine::Wait;
use crate::label::{Label, Layout};

const PAUSE: Wait = Wait::Seconds(1.0);

#[derive(Clone, Debug, Default)]
pub struct TextConsoleSimulator {
    listens: bool,
    has_text_changed: bool,
    total_visible_characters: usize,
    visible_count: usize,
    rests: bool,
}

impl TextConsoleSimulator {
    pub fn on_enable(&mut self) {
        self.listens = true;
    }

    pub fn on_disable(&mut self) {
        self.listens = false;
    }

    pub fn listens(&self) -> bool {
        self.listens
    }

    pub fn on_text_changed(&mut self) {
        self.has_text_changed = true;
    }

    pub fn start(&mut self, label: &mut Label, layout: &mut impl Layout) -> Wait {
        layout.force_mesh_update(label);
        self.total_visible_characters = label.info.character_count;
        self.visible_count = 0;
        self.rests = false;
        self.reveal_characters(label)
    }

    pub fn reveal_characters(&mut self, label: &mut Label) -> Wait {
        if std::mem::take(&mut self.rests) {
            self.visible_count = 0;
        } else {
            if std::mem::take(&mut self.has_text_changed) {
                self.total_visible_characters = label.info.character_count;
            }
            if self.visible_count > self.total_visible_characters {
                self.rests = true;
                return PAUSE;
            }
        }
        label.max_visible_characters = self.visible_count;
        self.visible_count += 1;
        Wait::Seconds(0.0)
    }
}

#[derive(Clone, Debug)]
pub struct RevealWords {
    total_word_count: usize,
    total_visible_characters: usize,
    counter: usize,
    visible_count: usize,
    rests: bool,
}

impl RevealWords {
    pub fn begin(label: &mut Label, layout: &mut impl Layout) -> Self {
        layout.force_mesh_update(label);
        Self {
            total_word_count: label.info.word_count,
            total_visible_characters: label.info.character_count,
            counter: 0,
            visible_count: 0,
            rests: false,
        }
    }

    pub fn reveal_words(&mut self, label: &mut Label) -> Option<Wait> {
        if !std::mem::take(&mut self.rests) {
            let word = self.counter % (self.total_word_count + 1);
            if word == 0 {
                self.visible_count = 0;
            } else if word < self.total_word_count {
                self.visible_count = label.info.words.get(word - 1)?.last_character_index + 1;
            } else {
                self.visible_count = self.total_visible_characters;
            }
            label.max_visible_characters = self.visible_count;
            if self.visible_count >= self.total_visible_characters {
                self.rests = true;
                return Some(PAUSE);
            }
        }
        self.counter += 1;
        Some(Wait::Seconds(0.1))
    }
}
