use std::path::Path;

use serde::{Deserialize, Serialize};
use sf_game::Game;

use crate::arena::Arena;
use crate::file;
use crate::outcome::fighter_in;
use crate::sight::FEATURES;

const KIND: &str = "sf-fight 1";
const ACTS: usize = 9;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fight {
    pub generation: u64,
    pub thinks: bool,
    pub has_the_bot_won: Option<bool>,
    pub scene: Option<u32>,
    pub frames_a_second: f32,
}

#[derive(Serialize, Deserialize)]
struct Header {
    fight: Fight,
    features: usize,
    acts: usize,
    pages: usize,
}

pub struct Diary {
    seat: usize,
    features: Vec<f32>,
    acts: Option<[f32; ACTS]>,
    pages: usize,
    text: Vec<f32>,
}

impl Diary {
    pub fn of(seat: usize) -> Self {
        Self { seat, features: vec![0.0; FEATURES], acts: None, pages: 0, text: vec![] }
    }

    pub fn note_the_buttons(&mut self, game: &Game) {
        let Some((acts, player)) = self.acts.as_mut().zip(game.controller_handler.players.get(self.seat)) else {
            return;
        };
        let (input, aim) = (player.input, fighter_in(game, self.seat).aim.forward);
        acts[..4].copy_from_slice(&[input.movement[0], input.movement[1], -aim.z, aim.y]);
        let pressed =
            [input.jump_pressed, input.punch_pressed, input.punch_held, input.throw_pressed, input.block_held];
        for (act, is_pressed) in acts[4..].iter_mut().zip(pressed) {
            *act = act.max(f32::from(u8::from(is_pressed)));
        }
    }

    pub fn turn_the_page(&mut self, arena: &Arena) {
        self.close_the_page();
        let is_there = arena.players > self.seat && arena.game.manager.in_fight && arena.is_alive(self.seat);
        if !is_there {
            return;
        }
        arena.look(self.seat, &mut self.features);
        let seen = || self.features.iter().enumerate().filter(|(_, value)| **value != 0.0);
        self.text.push(seen().count() as f32);
        self.text.extend(seen().flat_map(|(column, value)| [column as f32, *value]));
        self.acts = Some([0.0; ACTS]);
    }

    fn close_the_page(&mut self) {
        if let Some(acts) = self.acts.take() {
            self.text.extend(acts);
            self.pages += 1;
        }
    }

    pub fn forget(&mut self) {
        (self.acts, self.pages) = (None, 0);
        self.text.clear();
    }

    pub fn save(&mut self, path: &Path, fight: Fight) -> Result<(), String> {
        self.close_the_page();
        let header = Header { fight, features: FEATURES, acts: ACTS, pages: self.pages };
        let saved = if self.pages > 0 { file::save(path, KIND, &header, &[&self.text]) } else { Ok(()) };
        self.forget();
        saved
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub features: Vec<f32>,
    pub acts: [f32; ACTS],
}

pub fn read(path: &Path) -> Result<(Fight, Vec<Page>), String> {
    let cut = || format!("{}: it ends too early", path.display());
    let (header, text): (Header, Vec<f32>) = file::load(path, KIND)?;
    if (header.features, header.acts) != (FEATURES, ACTS) {
        return Err(format!("{}: written by eyes that saw other things", path.display()));
    }
    let mut rest = text.into_iter();
    let mut next = || rest.next().ok_or_else(cut);
    let mut pages = Vec::with_capacity(header.pages);
    for _ in 0..header.pages {
        let mut page = Page { features: vec![0.0; FEATURES], acts: [0.0; ACTS] };
        for _ in 0..next()? as usize {
            let column = next()? as usize;
            *page.features.get_mut(column).ok_or_else(cut)? = next()?;
        }
        for act in &mut page.acts {
            *act = next()?;
        }
        pages.push(page);
    }
    Ok((header.fight, pages))
}
