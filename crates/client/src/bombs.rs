use std::collections::BTreeMap;
use std::error::Error;
use std::sync::Arc;

use sf_characters::BombSpawn;
use sf_maps::draw::Art;
use sf_stage::{Frame, Level};

use crate::board::{Board, Sheet};
use crate::fight::{drawn, placed};

pub struct Bombs {
    template: Board,
    text: usize,
    shown: BTreeMap<(u64, usize), Board>,
}

impl Bombs {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen_of_the_bomb()?;
        let template = Board::new(art, screen);
        let text = template.find("TextMeshPro").ok_or("the bomb has no TextMeshPro")?;
        Ok(Self { template, text, shown: BTreeMap::new() })
    }

    pub fn boards(&self) -> [&Board; 1] {
        [&self.template]
    }

    pub fn step(&mut self, frame: Frame, levels: &BTreeMap<u64, Level>) {
        let mut before = std::mem::take(&mut self.shown);
        for (id, level) in levels {
            for node in BombSpawn::all_in(level).filter(|node| level.is_active(*node)) {
                let Some(seconds) = level.seconds_before_spawn(node) else { continue };
                let place = level.place_of(node);
                let mut board = before.remove(&(*id, node)).unwrap_or_else(|| self.template.clone());
                board.write_text(self.text, &BombSpawn::update(seconds));
                board.hold_at(0, drawn(place.position));
                board.turn_to(0, placed(place).to_scale_rotation_translation().1);
                board.step(frame);
                self.shown.insert((*id, node), board);
            }
        }
    }

    pub fn end_of_frame(&mut self) {
        self.shown.values_mut().for_each(Board::end_of_frame);
    }

    pub fn sheets(&self) -> impl Iterator<Item = Arc<[Sheet]>> {
        self.shown.values().map(|board| board.sheets(None))
    }
}
