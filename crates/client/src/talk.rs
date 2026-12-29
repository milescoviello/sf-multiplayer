use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use sf_maps::draw::{Art, ChatRules};
use sf_stage::Frame;
use winit::keyboard::KeyCode;

use crate::board::{Board, Sheet};

const LOWEST: Vec2 = Vec2::new(-11.28, -16.0);
const HIGHEST: Vec2 = Vec2::new(6.43, 16.0);

fn bubble_seconds(text: &str) -> f32 {
    const SECONDS: f32 = 1.5;
    const SECONDS_PER_LETTER: f32 = 0.075;
    SECONDS + text.encode_utf16().count() as f32 * SECONDS_PER_LETTER
}

struct Bubble {
    board: Board,
    seconds_left: f32,
}

pub struct Talk {
    template: Board,
    text: usize,
    bobs: usize,
    said: BTreeMap<u8, Bubble>,
    typed: Option<String>,
    rules: ChatRules,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Typing {
    Began,
    Changed,
    GaveUp,
    Said(String),
}

impl Talk {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn std::error::Error>> {
        let screen = art.screen("Character/Chat")?;
        let template = Board::new(art, screen);
        let find = |name: &str| template.find(name).ok_or_else(|| format!("the chat bubble has no {name}"));
        let (text, bobs) = (find("TextMeshPro")?, find("Anim")?);
        Ok(Self { text, bobs, said: BTreeMap::new(), typed: None, rules: art.chat_rules()?, template })
    }

    pub fn boards(&self) -> [&Board; 1] {
        [&self.template]
    }

    pub fn typed(&self) -> Option<&str> {
        self.typed.as_deref()
    }

    pub fn press(&mut self, key: KeyCode, letters: Option<&str>) -> Option<Typing> {
        let Some(typed) = &mut self.typed else {
            if key != KeyCode::Enter {
                return None;
            }
            self.typed = Some(String::new());
            return Some(Typing::Began);
        };
        match key {
            KeyCode::Enter | KeyCode::Escape => {
                let said = self.typed.take().filter(|typed| !typed.is_empty());
                Some(said.map_or(Typing::GaveUp, |said| Typing::Said(self.rules.polite(&said).to_owned())))
            }
            KeyCode::Backspace => {
                typed.pop();
                Some(Typing::Changed)
            }
            _ => {
                typed.extend(letters.unwrap_or_default().chars().filter(|letter| !letter.is_control()));
                Some(Typing::Changed)
            }
        }
    }

    pub fn say(&mut self, slot: u8, text: &str) -> bool {
        let bubble =
            self.said.entry(slot).or_insert_with(|| Bubble { board: self.template.clone(), seconds_left: 0.0 });
        let is_open = bubble.seconds_left > 0.0;
        if is_open {
            bubble.board.play(self.bobs);
        }
        bubble.seconds_left = bubble_seconds(text);
        bubble.board.switch(0, true);
        bubble.board.write_text(self.text, text);
        is_open
    }

    pub fn step(&mut self, real_seconds: f32, seconds: f32, head_of: impl Fn(u8) -> Option<Vec3>) {
        self.said.retain(|slot, bubble| {
            let Some(head) = head_of(*slot) else { return false };
            bubble.seconds_left -= seconds;
            if bubble.seconds_left < 0.0 {
                bubble.board.switch(0, false);
            }
            let flat = Vec2::new(head.y, head.z).clamp(LOWEST, HIGHEST);
            bubble.board.hold_at(0, Vec3::new(head.x, flat.x, flat.y));
            bubble.board.step(Frame { seconds, unscaled_seconds: real_seconds }, false);
            true
        });
    }

    pub fn end_of_frame(&mut self) {
        self.said.values_mut().for_each(|bubble| bubble.board.end_of_frame());
    }

    pub fn sheets(&self) -> impl Iterator<Item = Arc<[Sheet]>> {
        self.said.values().map(|bubble| bubble.board.sheets(None))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use sf_maps::draw::ChatRules;
    use winit::keyboard::KeyCode;

    use super::{Talk, Typing, bubble_seconds};
    use crate::board::Board;

    #[test]
    fn what_is_typed_is_said_politely() {
        let rules = ChatRules { rude: vec![vec!["Darn".into()]], instead: vec!["how nice".into()] };
        let template = Board::with(sf_maps::draw::Screen::default(), &[], [].into());
        let mut talk = Talk { template, text: 0, bobs: 0, said: BTreeMap::new(), typed: None, rules };
        assert_eq!(talk.press(KeyCode::KeyA, Some("a")), None);
        assert_eq!(talk.press(KeyCode::Enter, Some("\r")), Some(Typing::Began));
        assert_eq!(talk.press(KeyCode::Escape, None), Some(Typing::GaveUp));
        for (line, said) in [("hi!", "hi!"), ("oh darn it", "how nice")] {
            talk.press(KeyCode::Enter, None);
            for letter in line.chars() {
                talk.press(KeyCode::KeyA, Some(&letter.to_string()));
            }
            talk.press(KeyCode::KeyX, Some("x"));
            talk.press(KeyCode::Backspace, Some("\u{8}"));
            assert_eq!(talk.typed(), Some(line));
            assert_eq!(talk.press(KeyCode::Enter, None), Some(Typing::Said(said.into())));
        }
    }

    #[test]
    fn bubble_time_counts_utf16_code_units() {
        assert!((bubble_seconds("a") - 1.575).abs() < 1e-6);
        assert!((bubble_seconds("😀") - 1.65).abs() < 1e-6);
        assert!((bubble_seconds("a😀") - 1.725).abs() < 1e-6);
    }

    #[test]
    fn chat_filter_uses_the_game_replacement() {
        let rules = ChatRules {
            rude: vec![vec![], vec![], vec![], vec!["well actually".into()], vec![]],
            instead: vec![
                String::new(),
                String::new(),
                String::new(),
                "Everyone is different and thats fucking cool!".into(),
                String::new(),
            ],
        };
        assert_eq!(rules.polite("Well Actually, hi"), "Everyone is different and thats fucking cool!");
    }
}
