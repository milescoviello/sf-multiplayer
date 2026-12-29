use std::error::Error;
use std::sync::Arc;

use fastrand::Rng;
use glam::Vec3;
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::{Board, Sheet};
use crate::win_counter::WinCounter;

const COUNTED: [&str; 4] = ["3", "2", "1", "Fight"];
const SECONDS_PER_COUNT: f32 = 0.3;
const FRAMES_BEFORE_THE_COUNT: u8 = 3;
const NAMES: [&str; 4] = ["Player1Text", "Player2Text", "Player3Text", "Player4Text"];
const CARET: [f32; 4] = [0.196, 0.196, 0.196, 1.0];
const BLINKS_PER_SECOND: f32 = 0.85;

struct Count {
    waits_frames: u8,
    since: f32,
    said: usize,
}

#[derive(Default)]
struct MapInfo {
    animation: usize,
    name: usize,
    author: usize,
}

impl MapInfo {
    fn new(board: &Board) -> Result<Self, Box<dyn Error>> {
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the game's canvas has no {name}"));
        Ok(Self { animation: find("MapInfo")?, name: find("CurrentMapText")?, author: find("By")? })
    }
}

pub struct Announcer {
    pub board: Board,
    winner: usize,
    color: [f32; 4],
    counted: Vec<usize>,
    loading: usize,
    field: usize,
    typed: usize,
    typing_for: Option<f32>,
    words: Vec<String>,
    names: Vec<usize>,
    names_for: Option<f32>,
    map_info: MapInfo,
    map_info_hide_in: Option<f32>,
    win_counter: WinCounter,
    count: Option<Count>,
    random: Rng,
}

impl Announcer {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("GameCanvas")?;
        let mut board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the game's canvas has no {name}"));
        let (winner, loading) = (find("Wintext")?, find("CodeState")?);
        let (field, typed) = (find("TextMeshPro - InputField")?, find("Text")?);
        let map_info = MapInfo::new(&board)?;
        let counted = COUNTED.into_iter().map(find).collect::<Result<_, _>>()?;
        let names = NAMES.into_iter().map(find).collect::<Result<Vec<_>, _>>()?;
        for ((name, color), number) in names.iter().zip(art.colors_of_the_names()?).zip(1..) {
            board.write(*name, &format!("PLAYER {number}"), color);
        }
        let mut win_counter = WinCounter::new(&mut board)?;
        win_counter.start(&mut board, art, false, [None; 4])?;
        let words = art.words_for_winners()?;
        Ok(Self {
            board,
            winner,
            color: [1.0; 4],
            counted,
            loading,
            field,
            typed,
            typing_for: None,
            words,
            names,
            names_for: None,
            map_info,
            map_info_hide_in: None,
            win_counter,
            count: None,
            random: Rng::new(),
        })
    }

    pub fn praise(&mut self, winner: Option<[f32; 4]>, words: Option<usize>) {
        self.color = winner.unwrap_or(self.color);
        let words = words.map_or_else(|| self.random.choice(&self.words), |words| self.words.get(words));
        self.board.write(self.winner, words.map_or("", String::as_str), self.color);
        self.board.show(self.winner, true);
    }

    pub fn stop_praising(&mut self) {
        self.board.show(self.winner, false);
    }

    pub fn toggle_win_counter_visibility(&mut self, visible: bool, wins: [Option<u32>; 4]) {
        self.win_counter.toggle(&mut self.board, visible, wins);
    }

    pub fn increment_win_counter(&mut self, wins: [Option<u32>; 4]) {
        self.win_counter.increment(&mut self.board, wins);
    }

    pub fn show_the_names(&mut self) {
        self.names_for = Some(0.0);
    }

    pub fn assign_new_map(&mut self, name: &str, author: &str) {
        self.assign_text(name, author);
        self.show_map_info();
    }

    pub fn assign_text(&mut self, name: &str, author: &str) {
        self.assign_map_text(name);
        self.assign_author_text(author);
    }

    pub fn assign_map_text(&mut self, name: &str) {
        self.board.write_text(self.map_info.name, name);
    }

    pub fn assign_author_text(&mut self, author: &str) {
        self.board.write_text(self.map_info.author, author);
    }

    pub fn show_map_info(&mut self) {
        self.map_info_hide_in = None;
        self.board.switch(self.map_info.animation, false);
    }

    pub fn hide_map_info(&mut self) {
        self.map_info_hide_in = None;
        self.board.switch(self.map_info.animation, true);
    }

    pub fn hide_map_info_after(&mut self, seconds: f32) {
        self.map_info_hide_in = Some(seconds);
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

    pub fn count_down(&mut self) {
        self.count = Some(Count { waits_frames: FRAMES_BEFORE_THE_COUNT, since: 0.0, said: 0 });
    }

    pub fn tell_someone_loads(&mut self, is_loading: bool) {
        self.board.switch(self.loading, is_loading);
    }

    pub fn show_what_is_typed(&mut self, text: Option<&str>, seconds: f32) {
        self.board.show(self.field, text.is_some());
        self.board.switch(self.field, text.is_none());
        let Some(text) = text else {
            self.typing_for = None;
            return self.board.type_text(self.typed, "", None);
        };
        let typing_for = self.typing_for.get_or_insert(0.0);
        let is_lit = (*typing_for * BLINKS_PER_SECOND).fract() < 0.5;
        *typing_for += seconds;
        self.board.type_text(self.typed, text, is_lit.then_some(CARET));
    }

    fn count(&mut self, seconds: f32) {
        let Some(count) = &mut self.count else { return };
        if count.waits_frames > 0 {
            count.waits_frames -= 1;
            return;
        }
        while count.since >= count.said as f32 * SECONDS_PER_COUNT {
            let Some(element) = self.counted.get(count.said) else {
                self.count = None;
                return;
            };
            self.board.show(*element, true);
            count.said += 1;
        }
        count.since += seconds;
    }

    pub fn step_map_info(&mut self, real_seconds: f32) {
        let hide = if let Some(wait) = &mut self.map_info_hide_in {
            *wait -= real_seconds;
            *wait <= 0.0
        } else {
            false
        };
        if hide {
            self.hide_map_info();
        }
    }

    pub fn step(&mut self, real_seconds: f32, seconds: f32) {
        self.count(real_seconds);
        self.board.step(Frame { seconds, unscaled_seconds: real_seconds }, false);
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
    use std::collections::HashMap;

    use fastrand::Rng;
    use sf_maps::draw::{Element, Filling, Frame, Picture, Screen};
    use sf_maps::{Animated, Curve, Key, StateAnimation, StateCurve};

    use super::{Announcer, MapInfo};
    use crate::board::Board;
    use crate::win_counter::WinCounter;

    fn element(name: &str) -> Element {
        Element {
            name: name.into(),
            parent: None,
            is_active: true,
            frame: Some(Frame::default()),
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            label: None,
            picture: Some(Picture { sprite: None, color: [1.0; 4], filling: Filling::Solid, keeps_its_shape: false }),
            code_animation: None,
            state_animation: None,
            is_mask: false,
            stays_at_origin: false,
            selects_itself: false,
            button: None,
        }
    }

    fn announcer(board: Board) -> Announcer {
        Announcer {
            board,
            winner: 0,
            color: [1.0; 4],
            counted: Vec::new(),
            loading: 0,
            field: 0,
            typed: 0,
            typing_for: None,
            words: Vec::new(),
            names: Vec::new(),
            names_for: None,
            map_info: MapInfo::default(),
            map_info_hide_in: None,
            win_counter: WinCounter::default(),
            count: None,
            random: Rng::new(),
        }
    }

    fn state_animation() -> StateAnimation {
        let key = |time, value| Key { time, value, slope_in: 0.0, slope_out: 0.0 };
        let curve = Curve { keys: vec![key(0.0, 0.0), key(1.0, 1.0)] };
        let state = StateCurve { curve, duration: 0.4, multiplier: 1.0 };
        StateAnimation {
            animates: Animated::Position,
            starts_in_first: true,
            rect_scale: false,
            scale_with_time_scale: false,
            dont_play_for: 0.0,
            axes: [true, false, false],
            first: state.clone(),
            second: state,
        }
    }

    #[test]
    fn map_info_references_are_resolved_from_the_canvas() {
        let elements = ["MapInfo", "CurrentMapText", "By"].map(element).to_vec();
        let board = Board::with(Screen { elements }, &[], HashMap::new());
        let info = MapInfo::new(&board).expect("the map-info references exist");
        assert_eq!((info.animation, info.name, info.author), (0, 1, 2));
    }

    #[test]
    fn the_typing_field_is_hidden_without_text() {
        let board = Board::with(Screen { elements: vec![element("field")] }, &[], HashMap::new());
        let mut announcer = announcer(board);
        announcer.show_what_is_typed(None, 0.0);
        assert_eq!(announcer.sheets().len(), 0);
        announcer.show_what_is_typed(Some("hello"), 0.0);
        assert_ne!(announcer.sheets().len(), 0);
        announcer.show_what_is_typed(None, 0.0);
        assert_eq!(announcer.sheets().len(), 0);
    }

    #[test]
    fn map_info_uses_its_animation_and_hides_after_the_delay() {
        let mut map = element("MapInfo");
        map.state_animation = Some(state_animation());
        let board = Board::with(Screen { elements: vec![map] }, &[], HashMap::new());
        let mut announcer = announcer(board);
        announcer.assign_new_map("Woods1", "Landfall");
        assert!(!announcer.board.state1(0));
        announcer.hide_map_info_after(0.1);
        announcer.step_map_info(0.05);
        assert!(!announcer.board.state1(0));
        announcer.step_map_info(0.05);
        assert!(announcer.board.state1(0));
    }
}
