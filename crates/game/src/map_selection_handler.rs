use serde::{Deserialize, Serialize};
use sf_maps::{MapPack, Source, UnityRandom};

use crate::level_selection::NextLevel;

const MAP_WORLDS: [&str; 10] =
    ["Woods", "Desert", "Factory", "Castle", "Winter", "Laser", "Western", "Lava", "Xmas", "Halloween"];
const MAPS_PER_PAGE: usize = 8;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct SaveableCategory {
    pub category_name: String,
    pub category_active: bool,
    pub actives: Vec<bool>,
    pub indexes: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct SavedMaps {
    pub random_ordered_maps: bool,
    pub saveable_categories: Option<Vec<SaveableCategory>>,
}

#[derive(Clone, Debug)]
pub struct SingleMap {
    pub game_map: sf_maps::GameMap,
    pub scene: u32,
    pub pack_index: usize,
    pub index: String,
    pub name: String,
    pub is_locally_active: bool,
    pub source: Option<Source>,
    pub image_data: Option<Vec<u8>>,
    pub workshop: bool,
}

impl SingleMap {
    fn from_game_map(map: &sf_maps::GameMap, pack_index: usize) -> Self {
        let index = match &map.source {
            Some(Source::Folder(index)) => index.clone(),
            Some(Source::Workshop(id)) => id.to_string(),
            None => map.scene.to_string(),
        };
        Self {
            game_map: map.clone(),
            scene: map.scene,
            pack_index,
            index,
            name: map.name.clone(),
            is_locally_active: true,
            source: map.source.clone(),
            image_data: None,
            workshop: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MapCategory {
    pub name: &'static str,
    pub is_active: bool,
    pub maps: Vec<SingleMap>,
    pub index: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub left: Option<String>,
    pub right: Option<String>,
    pub up: Option<String>,
    pub down: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    pub map_index: String,
    pub image_data: Option<Vec<u8>>,
    pub is_default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectTarget {
    Category(usize),
    Map(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControllerButton {
    LeftBumper,
    RightBumper,
    Action3,
}

#[derive(Clone)]
pub struct MapSelectionHandler {
    pub categories: Vec<MapCategory>,
    pub random_order_maps: bool,
    last_played_map: Option<String>,
    last_selected_map: Option<String>,
    saved: Option<SavedMaps>,
    has_saved_data: bool,
    active: bool,
    max_pages: isize,
    page_index: isize,
    maps_per_page: usize,
    page_maps: Vec<Vec<SingleMap>>,
    category_navigation: Vec<Navigation>,
    map_navigation: Vec<Vec<Navigation>>,
    preview: Option<Preview>,
    pub workshop_maps: Vec<SingleMap>,
    selector_position: [f32; 3],
    selector_width: f32,
    used_keyboard: bool,
}

impl MapSelectionHandler {
    pub fn new(pack: &MapPack) -> Self {
        let mut categories: Vec<MapCategory> = MAP_WORLDS
            .iter()
            .enumerate()
            .map(|(index, name)| MapCategory {
                name,
                is_active: true,
                maps: pack
                    .maps
                    .iter()
                    .enumerate()
                    .filter(|(_, map)| map.world == *name)
                    .map(|(pack_index, map)| SingleMap::from_game_map(map, pack_index))
                    .collect(),
                index,
            })
            .collect();
        for (name, folder) in [("CustomLocal", true), ("CustomOnline", false)] {
            let maps: Vec<SingleMap> = pack
                .maps
                .iter()
                .enumerate()
                .filter(|(_, map)| {
                    matches!(
                        (&map.source, folder),
                        (Some(Source::Folder(_)), true) | (Some(Source::Workshop(_)), false)
                    )
                })
                .map(|(pack_index, map)| SingleMap::from_game_map(map, pack_index))
                .collect();
            if !maps.is_empty() {
                let index = categories.len();
                categories.push(MapCategory { name, is_active: true, maps, index });
            }
        }
        Self {
            categories,
            random_order_maps: false,
            last_played_map: None,
            last_selected_map: None,
            saved: None,
            has_saved_data: false,
            active: false,
            max_pages: 0,
            page_index: 0,
            maps_per_page: MAPS_PER_PAGE,
            page_maps: Vec::new(),
            category_navigation: Vec::new(),
            map_navigation: Vec::new(),
            preview: None,
            workshop_maps: Vec::new(),
            selector_position: [0.0; 3],
            selector_width: 0.0,
            used_keyboard: false,
        }
    }

    pub(crate) fn has_a_map(&self) -> bool {
        !self.random_candidates(false, &[], false).is_empty()
    }

    pub fn get_random_level(&mut self, random: &mut UnityRandom) -> Option<u32> {
        self.get_random_next_level(random, true, &[], false).map(|next| match next {
            NextLevel::Map(scene) => scene,
            NextLevel::CustomMap(_) | NextLevel::WorkshopMap(_) | NextLevel::Statistics => 0,
        })
    }

    pub fn get_random_next_level(
        &mut self,
        random: &mut UnityRandom,
        must_be_active: bool,
        blacklist: &[String],
        is_network_match: bool,
    ) -> Option<NextLevel> {
        let mut list = self.random_candidates(must_be_active, blacklist, is_network_match);
        if list.is_empty() && must_be_active {
            list = self.random_candidates(false, blacklist, is_network_match);
        }
        if list.is_empty() {
            return None;
        }
        let mut drawn = random.range(0, list.len() as i32) as usize;
        if !self.random_order_maps {
            drawn = self.ordered_draw(&list, drawn);
        }
        let (category, map) = list[drawn];
        let selected = self.categories[category].maps[map].clone();
        self.last_played_map = Some(selected.index.clone());
        Some(match selected.source {
            Some(Source::Workshop(_)) if selected.workshop => NextLevel::WorkshopMap(selected.pack_index),
            Some(Source::Folder(_) | Source::Workshop(_)) => NextLevel::CustomMap(selected.pack_index),
            None => NextLevel::Map(selected.scene),
        })
    }

    fn random_candidates(
        &self,
        must_be_active: bool,
        blacklist: &[String],
        is_network_match: bool,
    ) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for (category_index, category) in self.categories.iter().enumerate() {
            if (must_be_active && !category.is_active)
                || (is_network_match && category.name.eq_ignore_ascii_case("CustomLocal"))
            {
                continue;
            }
            for (map_index, map) in category.maps.iter().enumerate() {
                if (must_be_active && !map.is_locally_active) || blacklist.contains(&map.index) {
                    continue;
                }
                found.push((category_index, map_index));
            }
        }
        found
    }

    fn ordered_draw(&self, list: &[(usize, usize)], drawn: usize) -> usize {
        let Some(played) = &self.last_played_map else { return 0 };
        if let Some(position) = list.iter().position(|candidate| {
            let (category, map) = *candidate;
            self.categories[category].maps[map].index == *played
        }) {
            return (position + 1) % list.len();
        }
        let everything = self.active_maps(false);
        let Some(place) = everything.iter().position(|candidate| {
            let (category, map) = *candidate;
            self.categories[category].maps[map].index == *played
        }) else {
            return drawn;
        };
        let mut after = everything.iter().cycle().skip(place + 1).take(everything.len());
        let mut searched = 0;
        for (category, map) in after.by_ref() {
            if let Some(position) = list.iter().position(|candidate| *candidate == (*category, *map)) {
                return position;
            }
            searched += 1;
            if searched >= 1000 {
                break;
            }
        }
        drawn
    }

    fn active_maps(&self, must_be_active: bool) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for (category_index, category) in self.categories.iter().enumerate() {
            if must_be_active && !category.is_active {
                continue;
            }
            for (map_index, map) in category.maps.iter().enumerate() {
                if !must_be_active || map.is_locally_active {
                    found.push((category_index, map_index));
                }
            }
        }
        found
    }

    pub fn get_saved_data(&mut self, text: &str) -> Result<(), String> {
        if text.is_empty() {
            self.has_saved_data = false;
            return Ok(());
        }
        let saved: SavedMaps = serde_json::from_str(text).map_err(|error| error.to_string())?;
        self.has_saved_data = saved.saveable_categories.is_some();
        self.random_order_maps = saved.random_ordered_maps;
        let saved_categories = saved.saveable_categories.clone();
        self.saved = Some(saved);
        if let Some(categories) = saved_categories {
            for (index, category) in self.categories.iter_mut().enumerate() {
                let Some(saveable) = categories.get(index) else { continue };
                category.is_active = saveable.category_active;
                for map in &mut category.maps {
                    if let Some(position) = saveable.indexes.iter().position(|index| index == &map.index) {
                        map.is_locally_active = saveable.actives.get(position).copied().unwrap_or(true);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn update_saved_data(&mut self) -> String {
        let count = self.categories.len();
        let mut saved = self.saved.take().unwrap_or_default();
        saved.random_ordered_maps = self.random_order_maps;
        let mut categories = saved.saveable_categories.take().unwrap_or_default();
        categories.resize_with(count, SaveableCategory::default);
        for (index, category) in self.categories.iter().enumerate() {
            if category.maps.is_empty() {
                continue;
            }
            let saveable = &mut categories[index];
            category.name.clone_into(&mut saveable.category_name);
            saveable.category_active = category.is_active;
            saveable.actives = category.maps.iter().map(|map| map.is_locally_active).collect();
            saveable.indexes = category.maps.iter().map(|map| map.index.clone()).collect();
        }
        saved.saveable_categories = Some(categories);
        let text = serde_json::to_string(&saved).expect("saved maps serialize");
        self.saved = Some(saved);
        text
    }

    pub fn find_category_by_name(&self, name: &str) -> Option<usize> {
        self.categories.iter().position(|category| category.name.eq_ignore_ascii_case(name))
    }

    pub fn find_single_map_by_index(&self, index: &str) -> Option<(usize, usize)> {
        self.categories.iter().enumerate().find_map(|(category_index, category)| {
            category.maps.iter().position(|map| map.index == index).map(|map_index| (category_index, map_index))
        })
    }

    pub fn find_index_of_map_index(&self, category_index: usize, map_index: &str) -> isize {
        let Some(categories) = self.saved.as_ref().and_then(|saved| saved.saveable_categories.as_ref()) else {
            return -1;
        };
        let Some(category) = categories.get(category_index) else { return -1 };
        category.indexes.iter().position(|index| index == map_index).map_or(-1, |index| index as isize)
    }

    pub fn find_index_of_map_index_by_name(&self, category_name: &str, map_index: &str) -> isize {
        let Some(categories) = self.saved.as_ref().and_then(|saved| saved.saveable_categories.as_ref()) else {
            return -1;
        };
        let Some(category_index) =
            categories.iter().position(|category| category.category_name.eq_ignore_ascii_case(category_name))
        else {
            return -1;
        };
        self.find_index_of_map_index(category_index, map_index)
    }

    pub fn find_saved_category_by_name(&self, category_name: &str) -> isize {
        let Some(categories) = self.saved.as_ref().and_then(|saved| saved.saveable_categories.as_ref()) else {
            return -1;
        };
        categories
            .iter()
            .position(|category| category.category_name.eq_ignore_ascii_case(category_name))
            .map_or(-1, |index| index as isize)
    }

    pub fn get_maps(&self, category_index: usize, must_be_active: bool) -> Vec<SingleMap> {
        let Some(category) = self.categories.get(category_index) else { return Vec::new() };
        if must_be_active && !category.is_active {
            return Vec::new();
        }
        category.maps.iter().filter(|map| !must_be_active || map.is_locally_active).cloned().collect()
    }

    pub fn get_maps_for_page(&self, category_index: usize, page: isize) -> Vec<SingleMap> {
        let Some(category) = self.categories.get(category_index) else { return Vec::new() };
        let start = page.max(0) as usize * self.maps_per_page;
        if start > category.maps.len() {
            return Vec::new();
        }
        category.maps.iter().skip(start).take(self.maps_per_page).cloned().collect()
    }

    pub fn check_max_pages(&mut self) {
        let largest = self.categories.iter().map(|category| category.maps.len()).max().unwrap_or(0);
        self.max_pages = largest.div_ceil(self.maps_per_page) as isize;
    }

    pub fn populate_page(&mut self) {
        self.page_maps =
            self.categories.iter().map(|category| self.get_maps_for_page(category.index, self.page_index)).collect();
    }

    pub fn increment_index(&mut self) {
        self.page_index += 1;
        if self.page_index >= self.max_pages {
            self.page_index = self.max_pages - 1;
        } else {
            self.index_was_updated();
        }
    }

    pub fn decrement_index(&mut self) {
        self.page_index -= 1;
        if self.page_index < 0 {
            self.page_index = 0;
        } else {
            self.index_was_updated();
        }
    }

    pub fn index_was_updated(&mut self) {
        self.populate_page();
        self.update_ui_navigation();
    }

    pub fn on_right_arrow_clicked(&mut self) {
        self.increment_index();
        self.index_was_updated();
    }

    pub fn on_left_arrow_clicked(&mut self) {
        self.decrement_index();
    }

    pub fn update_ui_navigation(&mut self) {
        let page_maps = self.page_maps.clone();
        let count = page_maps.len();
        if count == 0 {
            self.category_navigation.clear();
            self.map_navigation.clear();
            return;
        }
        let mut category_navigation = Vec::with_capacity(count);
        let mut map_navigation = Vec::with_capacity(count);
        for (index, maps) in page_maps.iter().enumerate() {
            let mut category = Navigation::default();
            if let Some(first) = maps.first() {
                category.right = Some(first.index.clone());
            }
            category_navigation.push(category);
            let mut navigation_for_maps = Vec::with_capacity(maps.len());
            for (map_index, _) in maps.iter().enumerate() {
                let mut links = self
                    .map_navigation
                    .get(index)
                    .and_then(|navigation| navigation.get(map_index))
                    .cloned()
                    .unwrap_or_default();
                let next = (index + 1) % count;
                let previous = (index + count - 1) % count;
                if let Some(next_map) = page_maps[next].get(map_index.min(page_maps[next].len().saturating_sub(1))) {
                    links.down = Some(next_map.index.clone());
                }
                if let Some(previous_map) =
                    page_maps[previous].get(map_index.min(page_maps[previous].len().saturating_sub(1)))
                {
                    links.up = Some(previous_map.index.clone());
                }
                if map_index == 0 {
                    links.left = Some(format!("category:{index}"));
                } else {
                    links.left = Some(maps[map_index - 1].index.clone());
                }
                if map_index + 1 < maps.len() {
                    links.right = Some(maps[map_index + 1].index.clone());
                }
                navigation_for_maps.push(links);
            }
            map_navigation.push(navigation_for_maps);
        }
        self.category_navigation = category_navigation;
        self.map_navigation = map_navigation;
        if let Some(index) = &self.last_selected_map
            && let Some((category, _)) = self.find_single_map_by_index(index)
        {
            self.select_category(category, [0.0; 3], 0.0);
        }
    }

    pub fn select_category(&mut self, _category: usize, position: [f32; 3], width: f32) {
        self.selector_position = position;
        self.selector_position[1] = if self.used_keyboard { -1000.0 } else { position[1] - 0.4 };
        self.selector_width = width;
    }

    pub fn select_map(&mut self, category: usize, map: usize, position: [f32; 3], width: f32) {
        if let Some(map) = self.categories.get(category).and_then(|category| category.maps.get(map)) {
            self.last_selected_map = Some(map.index.clone());
        }
        self.select_category(category, position, width);
    }

    pub fn on_select(&mut self, target: SelectTarget, position: [f32; 3], width: f32) {
        match target {
            SelectTarget::Category(category) => self.select_category(category, position, width),
            SelectTarget::Map(category, map) => self.select_map(category, map, position, width),
        }
    }

    pub fn on_deselect(&mut self) {
        self.selector_position[1] = 1000.0;
    }

    pub fn on_preview(&mut self, category: usize, map: usize) {
        let Some(map) = self.categories.get(category).and_then(|category| category.maps.get(map)) else { return };
        let is_default = map.image_data.as_ref().is_none_or(Vec::is_empty);
        self.preview = Some(Preview {
            map_index: map.index.clone(),
            image_data: if is_default { None } else { map.image_data.clone() },
            is_default,
        });
    }

    pub fn apply_new_preview_texture(&mut self, preview: Preview) {
        self.preview = Some(preview);
    }

    pub fn toggle_category_active(&mut self, name: &str, on: bool) {
        if let Some(category) = self.find_category_by_name(name) {
            self.categories[category].is_active = on;
        }
    }

    pub fn toggle_map_active(&mut self, index: &str, on: bool) {
        if let Some((category, map)) = self.find_single_map_by_index(index) {
            self.categories[category].maps[map].is_locally_active = on;
        }
    }

    pub fn on_map_category_toggle(&mut self, category: usize, on: bool) {
        if let Some(category) = self.categories.get(category) {
            let name = category.name;
            self.toggle_category_active(name, on);
            self.update_saved_data();
        }
    }

    pub fn on_single_map_toggle(&mut self, category: usize, map: usize, on: bool) {
        if let Some(map) = self.categories.get(category).and_then(|category| category.maps.get(map)) {
            let index = map.index.clone();
            self.toggle_map_active(&index, on);
            self.update_saved_data();
        }
    }

    pub fn on_random_order_maps_toggle_clicked(&mut self, on: bool) {
        self.random_order_maps = on;
        self.update_saved_data();
    }

    pub fn disable_category(&mut self, name: &str) {
        self.toggle_category_active(name, false);
    }

    pub fn custom_maps_was_loaded(&mut self, maps: Vec<SingleMap>) {
        self.workshop_maps = maps;
        self.inject_custom_maps();
        self.check_max_pages();
        self.update_ui_navigation();
    }

    fn inject_custom_maps(&mut self) {
        let maps = self.workshop_maps.clone();
        for map in maps {
            let mut is_on = true;
            if self.has_saved_data {
                let index = self.find_index_of_map_index_by_name("CustomOnline", &map.index);
                if index >= 0 {
                    let category = self.find_saved_category_by_name("CustomOnline");
                    if let Some(saved) = self.saved.as_ref().and_then(|saved| saved.saveable_categories.as_ref())
                        && let Some(active) =
                            saved.get(category as usize).and_then(|category| category.actives.get(index as usize))
                    {
                        is_on = *active;
                    }
                }
            }
            let mut map = map;
            map.is_locally_active = is_on;
            map.workshop = true;
            if let Some(category) = self.find_category_by_name("CustomOnline") {
                self.categories[category].maps.push(map);
            }
        }
    }

    pub fn get_preset_map_category_from_name(&self, name: &str) -> Option<&'static str> {
        MAP_WORLDS.into_iter().chain(["CustomLocal", "CustomOnline"]).find(|world| world.eq_ignore_ascii_case(name))
    }

    pub fn find_free_world_enum(&self, current: &str) -> Option<&'static str> {
        MAP_WORLDS.into_iter().chain(["CustomLocal", "CustomOnline"]).find(|world| {
            !self.categories.iter().any(|category| {
                category.name.eq_ignore_ascii_case(world) && !category.name.eq_ignore_ascii_case(current)
            })
        })
    }

    pub fn add_new_category(&mut self, category: MapCategory) {
        self.categories.push(category);
    }

    pub fn add_new_map(&mut self, category: usize, map: SingleMap) {
        if let Some(category) = self.categories.get_mut(category) {
            category.maps.push(map);
        }
    }

    pub fn add_map_to_category(&mut self, category: usize, map: SingleMap) {
        self.add_new_map(category, map);
    }

    pub fn change_category_name(&mut self, category: usize, name: &'static str) {
        if let Some(category) = self.categories.get_mut(category) {
            category.name = name;
        }
    }

    pub fn listen_for_controller_input(&mut self, button: ControllerButton) {
        if !self.active {
            return;
        }
        match button {
            ControllerButton::LeftBumper => self.on_left_arrow_clicked(),
            ControllerButton::RightBumper => self.on_right_arrow_clicked(),
            ControllerButton::Action3 => {
                self.random_order_maps = !self.random_order_maps;
                self.update_saved_data();
            }
        }
    }

    pub fn start(&mut self, saved_text: &str) -> Result<(), String> {
        self.get_saved_data(saved_text)?;
        self.populate_page();
        self.update_ui_navigation();
        self.update_saved_data();
        self.check_max_pages();
        Ok(())
    }

    pub fn update(&mut self, button: ControllerButton) {
        self.listen_for_controller_input(button);
    }

    pub fn activate(&mut self) {
        self.active = true;
    }

    pub fn deactivate(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn page_index(&self) -> isize {
        self.page_index
    }

    pub fn max_pages(&self) -> isize {
        self.max_pages
    }

    pub fn page_maps(&self) -> &[Vec<SingleMap>] {
        &self.page_maps
    }

    pub fn category_navigation(&self) -> &[Navigation] {
        &self.category_navigation
    }

    pub fn map_navigation(&self) -> &[Vec<Navigation>] {
        &self.map_navigation
    }

    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    pub fn selector_position(&self) -> [f32; 3] {
        self.selector_position
    }

    pub fn selector_width(&self) -> f32 {
        self.selector_width
    }

    pub fn set_used_keyboard(&mut self, used: bool) {
        self.used_keyboard = used;
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{GameMap, MapPack, UnityRandom};

    use super::{MapSelectionHandler, SelectTarget};

    fn handler() -> MapSelectionHandler {
        let map = |world: &str, scene| GameMap { scene, world: world.into(), ..GameMap::default() };
        let maps = vec![map("Woods", 1), map("Woods", 2), map("Western", 39), map("Laser", 59)];
        MapSelectionHandler::new(&MapPack { maps, ..MapPack::default() })
    }

    fn played(handler: &mut MapSelectionHandler, count: usize) -> Vec<u32> {
        let mut random = UnityRandom::new(1);
        (0..count).filter_map(|_| handler.get_random_level(&mut random)).collect()
    }

    #[test]
    fn maps_come_in_the_order_of_the_worlds_and_start_again() {
        assert_eq!(played(&mut handler(), 5), [1, 2, 59, 39, 1]);
    }

    #[test]
    fn after_a_map_that_is_no_longer_chosen_comes_the_next_one_that_is() {
        let mut handler = handler();
        assert_eq!(played(&mut handler, 2), [1, 2]);
        handler.categories[0].is_active = false;
        assert_eq!(played(&mut handler, 3), [59, 39, 59]);
        handler.categories.iter_mut().for_each(|category| category.is_active = false);
        assert_eq!(played(&mut handler, 1), [39]);
    }

    #[test]
    fn in_random_order_the_number_drawn_decides() {
        let mut handler = handler();
        handler.random_order_maps = true;
        let mut random = UnityRandom::new(7);
        let wanted: Vec<u32> = (0..20).map(|_| [1, 2, 59, 39][random.range(0, 4) as usize]).collect();
        let mut random = UnityRandom::new(7);
        let found: Vec<u32> = (0..20).filter_map(|_| handler.get_random_level(&mut random)).collect();
        assert_eq!(found, wanted);
    }

    #[test]
    fn saved_choices_and_pages_survive_a_round_trip() {
        let mut original = handler();
        original.on_single_map_toggle(0, 0, false);
        original.on_map_category_toggle(1, false);
        original.on_random_order_maps_toggle_clicked(true);
        let text = original.update_saved_data();
        let mut restored = handler();
        restored.get_saved_data(&text).expect("saved maps parse");
        assert!(restored.random_order_maps);
        assert!(!restored.categories[0].maps[0].is_locally_active);
        assert!(!restored.categories[1].is_active);
        restored.check_max_pages();
        restored.populate_page();
        assert_eq!(restored.page_maps()[0].len(), 2);
        assert!(!restored.page_maps()[0][0].is_locally_active);
    }

    #[test]
    fn navigation_and_preview_follow_the_current_page() {
        let mut handler = handler();
        handler.check_max_pages();
        handler.populate_page();
        handler.update_ui_navigation();
        assert_eq!(handler.category_navigation()[0].right.as_deref(), Some("1"));
        assert_eq!(handler.map_navigation()[0][0].left.as_deref(), Some("category:0"));
        handler.on_preview(0, 0);
        assert!(handler.preview().expect("a preview").is_default);
        handler.on_select(SelectTarget::Map(0, 0), [1.0, 2.0, 3.0], 40.0);
        assert_eq!(handler.selector_position(), [1.0, 1.6, 3.0]);
        handler.on_deselect();
        assert_eq!(handler.selector_position()[1], 1000.0);
    }
}
