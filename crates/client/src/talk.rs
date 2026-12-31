use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use sf_game::chat_manager::ChatManager;
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::{Board, Sheet};

const LOWEST: Vec2 = Vec2::new(-11.28, -16.0);
const HIGHEST: Vec2 = Vec2::new(6.43, 16.0);

pub struct Talk {
    template: Board,
    text: usize,
    bobs: usize,
    bubbles: BTreeMap<u8, Board>,
}

impl Talk {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn std::error::Error>> {
        let screen = art.screen("Character/Chat")?;
        let template = Board::new(art, screen);
        let find = |name: &str| template.find(name).ok_or_else(|| format!("the chat bubble has no {name}"));
        let (text, bobs) = (find("TextMeshPro")?, find("Anim")?);
        Ok(Self { text, bobs, bubbles: BTreeMap::new(), template })
    }

    pub fn boards(&self) -> [&Board; 1] {
        [&self.template]
    }

    pub fn bob(&mut self, slot: u8) {
        self.bubbles.get_mut(&slot).into_iter().for_each(|bubble| bubble.play(self.bobs));
    }

    pub fn step<'a>(&mut self, frame: Frame, talkers: impl Iterator<Item = (u8, &'a ChatManager, Vec3)>) {
        let mut before = std::mem::take(&mut self.bubbles);
        for (slot, manager, head) in talkers {
            let mut bubble = before.remove(&slot).unwrap_or_else(|| self.template.clone());
            bubble.switch(0, manager.shows_the_bubble);
            bubble.write_text(self.text, &manager.text);
            let flat = Vec2::new(head.y, head.z).clamp(LOWEST, HIGHEST);
            bubble.hold_at(0, Vec3::new(head.x, flat.x, flat.y));
            bubble.step(frame);
            self.bubbles.insert(slot, bubble);
        }
    }

    pub fn end_of_frame(&mut self) {
        self.bubbles.values_mut().for_each(Board::end_of_frame);
    }

    pub fn sheets(&self) -> impl Iterator<Item = Arc<[Sheet]>> {
        self.bubbles.values().map(|bubble| bubble.sheets(None))
    }
}
