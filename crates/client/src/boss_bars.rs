use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::sync::Arc;

use sf_characters::{Event, PhaseText};
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::announcer::digits_of;
use crate::board::{Board, Sheet};
use crate::fight::Fight;

const WAIT: &str = "WAIT...";

pub struct BossBars {
    template: Board,
    digits: [usize; 4],
    bars: usize,
    red: usize,
    white: usize,
    phase_ring: usize,
    text: usize,
    shown: BTreeMap<u8, Board>,
    begun: BTreeSet<u8>,
}

impl BossBars {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("Character/GameCanvas")?;
        let board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the bar of the boss has no {name}"));
        let (bars, red, white) = (find("Bars")?, find("Red")?, find("White")?);
        let (phase_ring, text) = (find("Phase")?, find("TextMeshPro Text")?);
        let digits = digits_of(&board)?;
        Ok(Self {
            template: board,
            digits,
            bars,
            red,
            white,
            phase_ring,
            text,
            shown: BTreeMap::new(),
            begun: BTreeSet::new(),
        })
    }

    pub fn boards(&self) -> [&Board; 1] {
        [&self.template]
    }

    pub fn tell(&mut self, slot: u8, event: &Event) {
        match event {
            Event::PhaseBegan => _ = self.begun.insert(slot),
            Event::Counts { digit } => {
                self.shown.get_mut(&slot).into_iter().for_each(|board| board.show(self.digits[*digit], true));
            }
            _ => {}
        }
    }

    pub fn follow(&mut self, fight: &Fight, frame: Frame) {
        self.shown.retain(|slot, _| fight.fighter(*slot).is_some());
        for (slot, fighter) in fight.seats.iter().filter_map(|seat| Some((seat.slot, fight.fighter(seat.slot)?))) {
            let (boss_health, boss_timer) =
                (&fighter.movement_ability.boss_health, &fighter.movement_ability.boss_timer);
            let has_begun = self.begun.remove(&slot);
            if (boss_health.is_shown || has_begun) && !self.shown.contains_key(&slot) {
                let mut bar = self.template.clone();
                bar.color_by_id(slot.into());
                bar.step(Frame::of(0.0));
                self.shown.insert(slot, bar);
            }
            let Some(board) = self.shown.get_mut(&slot) else { continue };
            board.switch(self.bars, boss_health.is_shown);
            board.fill(self.red, boss_health.red);
            board.fill(self.white, boss_health.white);
            board.fill(self.phase_ring, boss_timer.phase_ring);
            match boss_timer.text {
                Some(PhaseText::Wait) => board.write_text(self.text, WAIT),
                Some(PhaseText::Name { weapon }) => {
                    let name = fight.brawl.anatomy.armory[weapon].settings.phase_name.as_deref();
                    board.write_text(self.text, name.unwrap_or_default());
                }
                None => {}
            }
            board.step(frame);
            if has_begun {
                board.play(self.text);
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
