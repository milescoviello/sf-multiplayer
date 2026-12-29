use std::collections::BTreeMap;
use std::error::Error;
use std::sync::Arc;

use sf_characters::{Event, PhaseText};
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::{Board, Sheet};
use crate::count_down::CountDown;
use crate::fight::Fight;

const WAIT: &str = "WAIT...";

#[derive(Clone)]
struct Bar {
    board: Board,
    count_down: CountDown,
}

pub struct BossBars {
    template: Bar,
    bars: usize,
    red: usize,
    white: usize,
    phase_ring: usize,
    text: usize,
    shown: BTreeMap<u8, Bar>,
}

impl BossBars {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("Character/GameCanvas")?;
        let board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the bar of the boss has no {name}"));
        let (bars, red, white) = (find("Bars")?, find("Red")?, find("White")?);
        let (phase_ring, text) = (find("Phase")?, find("TextMeshPro Text")?);
        let count_down = CountDown::new(&board)?;
        Ok(Self { template: Bar { board, count_down }, bars, red, white, phase_ring, text, shown: BTreeMap::new() })
    }

    pub fn boards(&self) -> [&Board; 1] {
        [&self.template.board]
    }

    pub fn tell(&mut self, slot: u8, event: &Event) {
        let Some(bar) = self.shown.get_mut(&slot) else { return };
        match event {
            Event::PhaseBegan => bar.board.play(self.text),
            Event::PhaseEnds => bar.count_down.count_down(),
            _ => {}
        }
    }

    pub fn follow(&mut self, fight: &Fight, frame: Frame, realtime_seconds: f32) {
        self.shown.retain(|slot, _| fight.fighter(*slot).is_some());
        for (slot, fighter) in fight.seats.iter().filter_map(|seat| Some((seat.slot, fight.fighter(seat.slot)?))) {
            let (boss_health, boss_timer) =
                (&fighter.movement_ability.boss_health, &fighter.movement_ability.boss_timer);
            if boss_health.is_shown && !self.shown.contains_key(&slot) {
                let mut bar = self.template.clone();
                bar.board.color_by_id(slot.into());
                bar.board.step(Frame { seconds: 0.0, unscaled_seconds: 0.0 }, false);
                self.shown.insert(slot, bar);
            }
            let Some(Bar { board, count_down }) = self.shown.get_mut(&slot) else { continue };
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
            count_down.count(board, realtime_seconds);
            board.step(frame, false);
        }
    }

    pub fn end_of_frame(&mut self) {
        self.shown.values_mut().for_each(|bar| bar.board.end_of_frame());
    }

    pub fn sheets(&self) -> impl Iterator<Item = Arc<[Sheet]>> {
        self.shown.values().map(|bar| bar.board.sheets(None))
    }
}
