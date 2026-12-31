use std::collections::BTreeMap;
use std::error::Error;
use std::sync::Arc;

use glam::Quat;
use sf_characters::Tint;
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::{Board, Sheet};
use crate::fight::Fight;

const WHITE: [f32; 4] = [1.0; 4];

#[derive(Clone)]
struct Shield {
    board: Board,
    times_begun: u32,
}

pub struct Shields {
    template: Shield,
    rotation: usize,
    arcs: [usize; 2],
    shown: BTreeMap<u8, Shield>,
}

impl Shields {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("Character/Effects/Block")?;
        let board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the shield has no {name}"));
        let (rotation, arcs) = (find("Rotation")?, [find("Image (1)")?, find("Image")?]);
        Ok(Self { template: Shield { board, times_begun: 0 }, rotation, arcs, shown: BTreeMap::new() })
    }

    pub fn boards(&self) -> [&Board; 1] {
        [&self.template.board]
    }

    pub fn follow(&mut self, fight: &Fight, frame: Frame, color_of: impl Fn(u8) -> [f32; 4]) {
        self.shown.retain(|slot, _| fight.fighter(*slot).is_some());
        for seat in &fight.seats {
            let Some((fighter, hip)) = fight.fighter(seat.slot).zip(fight.hip(seat.slot)) else { continue };
            let own = &fighter.block_animation;
            let Shield { board, times_begun } = self.shown.entry(seat.slot).or_insert_with(|| self.template.clone());
            let turn = fighter.aim.rotation();
            board.hold_at(0, hip);
            board.turn_to(self.rotation, Quat::from_xyzw(turn.x, turn.y, turn.z, turn.w));
            for (arc, amount) in self.arcs.into_iter().zip(own.fill_amounts) {
                board.show(arc, own.is_shown);
                board.fill(arc, amount);
                match own.tint {
                    Tint::OfTheFiles => {}
                    Tint::OfThePlayer => board.color_the_picture(arc, color_of(seat.slot)),
                    Tint::White => board.color_the_picture(arc, WHITE),
                }
            }
            board.step(frame);
            if std::mem::replace(times_begun, own.times_begun) != own.times_begun {
                board.play_during(self.rotation, frame);
            }
        }
    }

    pub fn end_of_frame(&mut self) {
        self.shown.values_mut().for_each(|shield| shield.board.end_of_frame());
    }

    pub fn sheets(&self) -> impl Iterator<Item = Arc<[Sheet]>> {
        self.shown.values().map(|shield| shield.board.sheets(None))
    }
}
