use std::error::Error;
use std::fmt;

use sf_game::workshop::{Friends, ItemState, QueryCompleted, Workshop};
use sf_game::{MapSelectionHandler, MapType, MapWrapper};

use crate::board::Board;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapDataTooShort;

impl fmt::Display for MapDataTooShort {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "the bytes that stand for the map are too few")
    }
}

impl Error for MapDataTooShort {}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pressed {
    pub right_trigger: bool,
    pub action3: bool,
    pub c: bool,
    pub left_mouse_button: bool,
}

#[derive(Clone, Copy, Debug)]
struct WaitingForLove {
    user: u64,
    has_just_begun: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CustomMapInfoSubscriberHandler {
    map_info_anim: usize,
    subscribe_anim: usize,
    punches: [usize; 3],
    map_name_text: usize,
    author_text: usize,
    current_map_id: u64,
    active: bool,
    number_of_punches: usize,
    waiting_for_love: Vec<WaitingForLove>,
}

impl CustomMapInfoSubscriberHandler {
    pub fn awake(board: &Board) -> Result<Self, Box<dyn Error>> {
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the game's canvas has no {name}"));
        let map_info_anim = find("MapInfo")?;
        let inside = |element: usize, name: &str| {
            let missing = || format!("{} of the game's canvas has no {name}", board.name(element));
            board.find_object(element, name).ok_or_else(missing)
        };
        let map_name_text = inside(map_info_anim, "CurrentMapText")?;
        let author_text = inside(map_info_anim, "By")?;
        let subscribe_anim = find("Subscribe")?;
        let punch = |name: &str| inside(subscribe_anim, name);
        let punches = [punch("Image1")?, punch("Image2")?, punch("Image3")?];
        Ok(Self { map_info_anim, subscribe_anim, punches, map_name_text, author_text, ..Self::default() })
    }

    pub fn on_steam_ugc_query_completed(
        &mut self,
        query: Option<QueryCompleted>,
        board: &mut Board,
        steam: &mut (impl Workshop + Friends),
    ) {
        let Some(QueryCompleted { handle, is_ok: true, .. }) = query else { return };
        let Some(details) = steam.query_result(handle, 0) else { return };
        if steam.request_user_information(details.owner, true) {
            self.assign_map_text(board, &details.title);
            let waiting = WaitingForLove { user: details.owner, has_just_begun: true };
            self.go_on_waiting(waiting, board, steam);
        } else {
            let name = steam.get_friend_persona_name(details.owner);
            self.current_map_id = details.publish_id;
            self.assign_text(board, &details.title, &name);
            self.show_map_info(board);
        }
    }

    fn go_on_waiting(&mut self, waiting: WaitingForLove, board: &mut Board, friends: &mut impl Friends) {
        if friends.request_user_information(waiting.user, true) {
            self.waiting_for_love.push(waiting);
            return;
        }
        let name = friends.get_friend_persona_name(waiting.user);
        self.assign_author_text(board, &name);
        self.show_map_info(board);
    }

    pub fn run_the_coroutines(&mut self, board: &mut Board, friends: &mut impl Friends) {
        let (begun, waiting) =
            std::mem::take(&mut self.waiting_for_love).into_iter().partition(|own| own.has_just_begun);
        self.waiting_for_love = begun;
        self.waiting_for_love.iter_mut().for_each(|own| own.has_just_begun = false);
        for own in waiting {
            self.go_on_waiting(own, board, friends);
        }
    }

    pub fn show_map_info(&self, board: &mut Board) {
        board.switch(self.map_info_anim, false);
    }

    pub fn hide_map_info(&self, board: &mut Board) {
        board.switch(self.map_info_anim, true);
    }

    pub fn assign_author_text(&self, board: &mut Board, author: &str) {
        board.write_text(self.author_text, author);
    }

    pub fn assign_map_text(&self, board: &mut Board, map_title: &str) {
        board.write_text(self.map_name_text, map_title);
    }

    pub fn assign_text(&self, board: &mut Board, map_title: &str, author_name: &str) {
        self.assign_map_text(board, map_title);
        self.assign_author_text(board, author_name);
    }

    pub fn assign_new_map(
        &mut self,
        new_map: &MapWrapper,
        maps: &MapSelectionHandler,
        board: &mut Board,
        steam: &mut (impl Workshop + Friends),
    ) -> Result<(), MapDataTooShort> {
        let data = &new_map.map_data;
        if new_map.map_type == MapType::CustomOnline as u8 {
            let map = data.first_chunk::<8>().ok_or(MapDataTooShort)?;
            steam.query_details(&[u64::from_le_bytes(*map)]);
            return Ok(());
        }
        self.current_map_id = 0;
        let (index, author) = if new_map.map_type == MapType::Landfall as u8 {
            let scene = data.first_chunk::<4>().ok_or(MapDataTooShort)?;
            (i32::from_le_bytes(*scene).to_string(), "Landfall".to_owned())
        } else if new_map.map_type == MapType::CustomLocal as u8 {
            (new_map.path().ok_or(MapDataTooShort)?, steam.get_persona_name())
        } else {
            return Ok(());
        };
        if let Some((category, map)) = maps.find_single_map_by_index(&index) {
            self.assign_text(board, &maps.categories[category].category_maps[map].map_name, &author);
            self.show_map_info(board);
        }
        Ok(())
    }

    pub fn hide_subscribe(&mut self, board: &mut Board) {
        board.switch(self.subscribe_anim, true);
        self.active = false;
        self.reset_all_punches(board);
    }

    pub fn show_subscribe(&mut self, board: &mut Board, workshop: &impl Workshop) {
        if self.current_map_id == 0 || workshop.item_state(self.current_map_id).has(ItemState::SUBSCRIBED) {
            return;
        }
        board.switch(self.subscribe_anim, false);
        self.active = true;
    }

    pub fn update(&mut self, pressed: Pressed, board: &mut Board, workshop: &mut impl Workshop) {
        if self.active {
            self.listen_for_punches(pressed, board, workshop);
        }
    }

    fn listen_for_punches(&mut self, pressed: Pressed, board: &mut Board, workshop: &mut impl Workshop) {
        if pressed.right_trigger || pressed.action3 || pressed.c || pressed.left_mouse_button {
            self.do_punch(board, workshop);
        }
    }

    fn do_punch(&mut self, board: &mut Board, workshop: &mut impl Workshop) {
        self.number_of_punches += 1;
        let last = self.punches.len();
        board.switch(self.punches[self.number_of_punches.min(last) - 1], false);
        if self.number_of_punches >= last {
            self.subscribe_to(workshop);
        }
    }

    fn subscribe_to(&self, workshop: &mut impl Workshop) {
        workshop.subscribe_item(self.current_map_id);
    }

    fn reset_all_punches(&mut self, board: &mut Board) {
        for punch in self.punches {
            board.switch(punch, true);
        }
        self.number_of_punches = 0;
    }
}

#[cfg(test)]
mod tests;
