use std::collections::BTreeSet;
use std::error::Error;
use std::sync::Arc;

use glam::Vec3;
use sf_game::chat_manager::Chat;
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::{Board, Sheet};
use crate::custom_map_info_subscriber_handler::CustomMapInfoSubscriberHandler;
use crate::win_counter_ui::WinCounterUI;

const NAMES: [&str; 4] = ["Player1Text", "Player2Text", "Player3Text", "Player4Text"];

pub struct Announcer {
    pub board: Board,
    winner: usize,
    color: [f32; 4],
    loading: usize,
    field: usize,
    typed: usize,
    words: Vec<String>,
    names: Vec<usize>,
    names_for: Option<f32>,
    map_info: CustomMapInfoSubscriberHandler,
    win_counter_ui: WinCounterUI,
    digits: [usize; 4],
}

pub fn digits_of(board: &Board) -> Result<[usize; 4], String> {
    let digit = |name: &str| board.find(name).ok_or_else(|| format!("nothing to count down with: no {name}"));
    Ok([digit("3")?, digit("2")?, digit("1")?, digit("Fight")?])
}

impl Announcer {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("GameCanvas")?;
        let mut board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the game's canvas has no {name}"));
        let (winner, loading) = (find("Wintext")?, find("CodeState")?);
        let (field, typed) = (find("TextMeshPro - InputField")?, find("Text")?);
        let map_info = CustomMapInfoSubscriberHandler::awake(&board)?;
        let digits = digits_of(&board)?;
        let names = NAMES.into_iter().map(find).collect::<Result<Vec<_>, _>>()?;
        for ((name, color), number) in names.iter().zip(art.colors_of_the_names()?).zip(1..) {
            board.write(*name, &format!("PLAYER {number}"), color);
        }
        let win_counter_ui = WinCounterUI::new(&mut board, art)?;
        let words = art.words_for_winners()?;
        Ok(Self {
            board,
            winner,
            color: [1.0; 4],
            loading,
            field,
            typed,
            words,
            names,
            names_for: None,
            map_info,
            win_counter_ui,
            digits,
        })
    }

    pub fn praise(&mut self, winner: Option<[f32; 4]>, words: usize) {
        self.color = winner.unwrap_or(self.color);
        self.board.write(self.winner, self.words.get(words).map_or("", String::as_str), self.color);
        self.board.show(self.winner, true);
    }

    pub fn stop_praising(&mut self) {
        self.board.show(self.winner, false);
    }

    pub fn toggle_win_counter_visibility(&mut self, is_visible: bool, wins: &[Option<u32>]) {
        self.win_counter_ui.toggle_win_counter_visibility(&mut self.board, is_visible, wins);
    }

    pub fn refresh_win_texts(&mut self, wins: &[Option<u32>]) {
        self.win_counter_ui.refresh_win_texts(&mut self.board, wins);
    }

    pub fn show_the_names(&mut self) {
        self.names_for = Some(0.0);
    }

    pub fn assign_new_map(&mut self, name: &str, author: &str) {
        self.map_info.assign_text(&mut self.board, name, author);
        self.map_info.show_map_info(&mut self.board);
    }

    pub fn assign_author_text(&mut self, author: &str) {
        self.map_info.assign_author_text(&mut self.board, author);
    }

    pub fn hide_map_info(&mut self) {
        self.map_info.hide_map_info(&mut self.board);
    }

    pub fn name_the_players(&mut self, names: &[String]) {
        for (place, name) in self.names.iter().zip(names) {
            self.board.write_text(*place, name);
        }
    }

    pub fn follow_the_names_all_the_time(&mut self, torso_of: impl Fn(u8) -> Option<Vec3>) {
        const WHILE_THEY_ARE_SHOWN: f32 = 1.0;
        self.names_for = Some(WHILE_THEY_ARE_SHOWN);
        self.follow_the_names(0.0, torso_of);
    }

    pub fn follow_the_names(&mut self, seconds: f32, torso_of: impl Fn(u8) -> Option<Vec3>) {
        const FROM: f32 = 0.5;
        const UNTIL: f32 = 3.0;
        const ABOVE: Vec3 = Vec3::new(0.0, 1.5, 0.0);
        let Some(shown_for) = &mut self.names_for else { return };
        *shown_for += seconds;
        let is_shown = (FROM..UNTIL).contains(shown_for);
        for (slot, name) in (0..).zip(&self.names) {
            let torso = torso_of(slot);
            self.board.switch(*name, is_shown && torso.is_some());
            if let Some(torso) = torso {
                self.board.hold_at(*name, torso + ABOVE);
            }
        }
    }

    pub fn count(&mut self, digit: usize) {
        self.board.show(self.digits[digit], true);
    }

    pub fn tell_someone_loads(&mut self, is_loading: bool) {
        self.board.switch(self.loading, is_loading);
    }

    pub fn letters_to_type_with(&self) -> BTreeSet<char> {
        self.board.letters_of(self.typed)
    }

    pub fn show_the_chat_field(&mut self, chat: &mut Chat) {
        self.board.switch(self.field, chat.field_is_in_state1);
        self.board.type_text(self.typed, &mut chat.field);
    }

    pub fn step(&mut self, frame: Frame) {
        self.board.step(frame);
    }

    pub fn end_of_frame(&mut self) {
        self.board.end_of_frame();
    }

    pub fn sheets(&self) -> Arc<[Sheet]> {
        self.board.sheets(None)
    }
}
