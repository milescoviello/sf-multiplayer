use super::label::Label;
use super::pointer::Pointer;
use super::text_event_check::Selection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canvas<Camera> {
    pub is_an_overlay: bool,
    pub world_camera: Option<Camera>,
}

pub fn camera_of<Camera>(is_on_a_canvas: bool, canvas: Option<Canvas<Camera>>, main: Option<Camera>) -> Option<Camera> {
    if is_on_a_canvas { canvas.filter(|own| !own.is_an_overlay).and_then(|own| own.world_camera) } else { main }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selections {
    pub told: Vec<Selection>,
    pub has_failed: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TextEventHandler {
    selected_link: Option<usize>,
    last_char_index: Option<usize>,
    last_word_index: Option<usize>,
    last_line_index: Option<usize>,
}

fn is_new(last: &mut Option<usize>, found: Option<usize>) -> Option<usize> {
    let new = found.filter(|_| found != *last);
    *last = new.or(*last);
    new
}

impl TextEventHandler {
    pub fn late_update(&mut self, label: &Label, pointer: &impl Pointer) -> Selections {
        let mut own = Selections::default();
        if pointer.is_over(label) {
            own.has_failed = self.tell(label, pointer, &mut own.told).is_none();
        }
        own
    }

    fn tell(&mut self, label: &Label, pointer: &impl Pointer, told: &mut Vec<Selection>) -> Option<()> {
        let info = &label.info;
        if let Some(index) = is_new(&mut self.last_char_index, pointer.visible_character(label)) {
            told.push(Selection::Character { character: info.characters[index].character, index: index as i32 });
        }
        if let Some(index) = is_new(&mut self.last_word_index, pointer.word(label)) {
            let word = info.words[index];
            let letters = &info.characters[word.first_character_index..=word.last_character_index];
            told.push(Selection::Word {
                word: letters.iter().map(|own| own.character).collect(),
                first_character_index: word.first_character_index as i32,
                length: word.character_count as i32,
            });
        }
        if let Some(index) = is_new(&mut self.last_line_index, pointer.line(label)) {
            let line = info.lines[index];
            let known = line.character_count.min(info.characters.len());
            let letters = info.characters.get(line.first_character_index..)?.get(..known)?;
            let missing = line.character_count - known;
            told.push(Selection::Line {
                text: letters.iter().map(|own| own.character).chain(std::iter::repeat_n('\0', missing)).collect(),
                first_character_index: line.first_character_index as i32,
                length: line.character_count as i32,
            });
        }
        if let Some(index) = is_new(&mut self.selected_link, pointer.link(label)) {
            let link = &info.links[index];
            told.push(Selection::Link { id: link.id.clone(), text: info.link_text(link), index: index as i32 });
        }
        Some(())
    }
}
