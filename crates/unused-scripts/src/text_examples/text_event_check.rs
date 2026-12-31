#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    Character { character: char, index: i32 },
    Word { word: String, first_character_index: i32, length: i32 },
    Line { text: String, first_character_index: i32, length: i32 },
    Link { id: String, text: String, index: i32 },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TextEventCheck {
    listeners: usize,
}

impl TextEventCheck {
    pub fn on_enable(&mut self, has_a_handler: bool) {
        self.listeners += usize::from(has_a_handler);
    }

    pub fn on_disable(&mut self, has_a_handler: bool) {
        if has_a_handler {
            self.listeners = 0;
        }
    }

    pub fn hear(&self, selection: &Selection) -> Vec<String> {
        let log = match selection {
            Selection::Character { character, index } => on_character_selection(*character, *index),
            Selection::Word { word, first_character_index, length } => {
                on_word_selection(word, *first_character_index, *length)
            }
            Selection::Line { text, first_character_index, length } => {
                on_line_selection(text, *first_character_index, *length)
            }
            Selection::Link { id, text, index } => on_link_selection(id, text, *index),
        };
        vec![log; self.listeners]
    }
}

fn on_character_selection(character: char, index: i32) -> String {
    format!("Character [{character}] at Index: {index} has been selected.")
}

fn on_word_selection(word: &str, first: i32, length: i32) -> String {
    format!("Word [{word}] with first character index of {first} and length of {length} has been selected.")
}

fn on_line_selection(text: &str, first: i32, length: i32) -> String {
    format!("Line [{text}] with first character index of {first} and length of {length} has been selected.")
}

fn on_link_selection(id: &str, text: &str, index: i32) -> String {
    format!("Link Index: {index} with ID [{id}] and Text \"{text}\" has been selected.")
}
