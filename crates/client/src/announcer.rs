use std::collections::BTreeSet;
use std::error::Error;
use std::sync::Arc;

use glam::Vec3;
use sf_game::chat_manager::Chat;
use sf_game::{MapSelectionHandler, MapWrapper};
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::{Board, Sheet};
use crate::custom_map_info_subscriber_handler::{CustomMapInfoSubscriberHandler, MapDataTooShort};
use crate::win_counter_ui::WinCounterUI;
use crate::without_steam::WithoutSteam;

const SELECTION_COLOR: [f32; 4] = [0.162_683_81, 0.255_419_58, 0.375, 0.752_941_2];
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
    last_applied_scale: f32,
}

pub fn digits_of(board: &Board) -> Result<[usize; 4], String> {
    let digit = |name: &str| board.find(name).ok_or_else(|| format!("nothing to count down with: no {name}"));
    Ok([digit("3")?, digit("2")?, digit("1")?, digit("Fight")?])
}

fn grown(Vec3 { x, y, z }: Vec3, before: f32, scale: f32) -> Vec3 {
    let grown = |side: f32| (f64::from(side) / f64::from(before) * f64::from(scale)) as f32;
    Vec3::new(grown(x), grown(y), z)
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
            last_applied_scale: 1.0,
        })
    }

    pub fn praise(&mut self, winner: Option<[f32; 4]>, words: usize, unscaled_seconds: f32) {
        self.color = winner.unwrap_or(self.color);
        self.board.write(self.winner, self.words.get(words).map_or("", String::as_str), self.color);
        self.board.show_since(self.winner, unscaled_seconds);
    }

    pub fn change_map_size(&mut self, scale: f32) {
        const CANVAS: usize = 0;
        self.board.show(self.winner, false);
        let before = std::mem::replace(&mut self.last_applied_scale, scale);
        self.board.scale(CANVAS, grown(self.board.scale_of(CANVAS), before, scale));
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

    pub fn assign_new_map(&mut self, map: &MapWrapper, maps: &MapSelectionHandler) -> Result<(), MapDataTooShort> {
        self.map_info.hide_subscribe(&mut self.board);
        self.map_info.assign_new_map(map, maps, &mut self.board, &mut WithoutSteam)
    }

    pub fn show_subscribe(&mut self) {
        self.map_info.show_subscribe(&mut self.board, &WithoutSteam);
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
        self.board.type_text(self.typed, &mut chat.field, SELECTION_COLOR);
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

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use sf_physics::math::vec3;

    use super::grown;
    use crate::answers::{compare, list};
    use crate::back_ground::BackGround;
    use crate::dice::Dice;

    fn some(dice: &mut Dice, parts: f32) -> f32 {
        (1 + dice.roll(40)) as f32 / parts
    }

    fn side(dice: &mut Dice, parts: f32) -> [f32; 3] {
        std::array::from_fn(|_| some(dice, parts))
    }

    #[test]
    fn canvas_bars_and_backgrounds_grow_with_the_map_as_in_the_game() {
        compare("MapSizeOnTheScreen", |dice, answers| {
            dice.roll(1_000_000);
            let mut canvas = Vec3::from(side(dice, 300.0));
            let mut backgrounds: [BackGround; 2] = std::array::from_fn(|_| {
                let [x, y, z] = side(dice, 13.0);
                BackGround::start(vec3(0.0, 0.0, 0.0), vec3(x, y, z), vec![], 1.0)
            });
            let mut before = 1.0;
            for _ in 0..6 {
                let choices = [10.0, some(dice, 3.0), some(dice, 0.7)];
                let scale = dice.of(&choices) / 10.0;
                answers.ask("OnMapSizeChanged", Some("nothing".into()));
                canvas = grown(canvas, std::mem::replace(&mut before, scale), scale);
                for own in &mut backgrounds {
                    own.grow_with_the_map(scale);
                }
                let backgrounds = backgrounds.iter().flat_map(|own| own.local_scale.to_array());
                let sides = canvas.to_array().into_iter().chain([1.0, scale, scale]).chain(backgrounds);
                answers.say(format_args!("no {}", list(sides.map(|side| format!("{:08x}", side.to_bits())))));
            }
        });
    }
}
