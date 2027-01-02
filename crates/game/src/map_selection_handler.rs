use std::collections::BTreeMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};
use sf_incontrol::{InputControlType, InputDevice};
use sf_maps::UnityRandom;

use crate::level_selection::LevelSelection;
use crate::map_selection_preview_ui::{MapSelectionPreviewUI, PreviewTexture};
use crate::map_worlds_enum::MapWorldsEnum;
use crate::single_map_ui::{LocalWorkshopWrapper, SingleMapUI};
use crate::single_weapon_cell_ui::SingleWeaponCellUI;
use crate::steam::{Steam, SteamRequest};
use crate::workshop_map_wrapper::WorkshopMapWrapper;

const MAPS_PER_PAGE: usize = 8;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", default)]
pub struct SaveableCategory {
    pub category_name: String,
    pub category_active: bool,
    pub actives: Vec<bool>,
    pub indexes: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", default)]
pub struct SavedMaps {
    pub random_ordered_maps: bool,
    pub saveable_categories: Option<Vec<SaveableCategory>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetMapCategoryUI {
    pub world_enum: MapWorldsEnum,
    pub maps: Vec<PresetSingleMapUI>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetSingleMapUI {
    pub map_name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapSelectionMenu {
    pub preset_maps: Vec<PresetMapCategoryUI>,
    pub category_active_color: [f32; 4],
    pub category_deactive_color: [f32; 4],
    pub random_order_maps_toggle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Category(usize),
    Map(usize, usize),
    RandomOrder,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToggleUI {
    pub is_on: bool,
    pub navigation: Navigation,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub select_on_left: Option<Toggle>,
    pub select_on_right: Option<Toggle>,
    pub select_on_up: Option<Toggle>,
    pub select_on_down: Option<Toggle>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapCategoryUI {
    pub category_name: String,
    pub is_active: bool,
    pub index: usize,
    pub category_maps: Vec<SingleMapUI>,
    pub category_toggle: ToggleUI,
    pub text: String,
    pub panel_color: Option<[f32; 4]>,
}

impl MapCategoryUI {
    pub fn new(category_name: &str, index: usize) -> Self {
        Self {
            category_name: category_name.to_owned(),
            is_active: true,
            index,
            category_maps: vec![],
            category_toggle: ToggleUI { is_on: true, navigation: Navigation::default() },
            text: category_name.to_uppercase(),
            panel_color: None,
        }
    }

    pub fn change_name(&mut self, new_name: &str) {
        new_name.clone_into(&mut self.category_name);
    }

    pub fn add_map_to_category(&mut self, new_map: SingleMapUI) {
        self.category_maps.push(new_map);
    }

    pub fn get_maps_for_page(&self, page: usize, nr_of_maps: usize) -> Range<usize> {
        let count = self.category_maps.len();
        let first = page * nr_of_maps;
        if first > count { 0..0 } else { first..(first + nr_of_maps).min(count) }
    }

    pub(crate) fn is_named(&self, name: &str) -> bool {
        self.category_name.eq_ignore_ascii_case(name)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bumpers {
    pub left_bumper: bool,
    pub right_bumper: bool,
    pub action3: bool,
}

impl Bumpers {
    pub fn of(active_device: Option<&InputDevice>) -> Self {
        let was_pressed = |button| {
            let control = active_device.and_then(|device| device.get_control(button));
            control.is_some_and(|control| control.was_pressed())
        };
        Self {
            left_bumper: was_pressed(InputControlType::LeftBumper),
            right_bumper: was_pressed(InputControlType::RightBumper),
            action3: was_pressed(InputControlType::Action3),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MapSelectionHandler {
    pub categories: Vec<MapCategoryUI>,
    pub menu: MapSelectionMenu,
    pub random_order_maps: bool,
    pub active: bool,
    pub selector: [f32; 3],
    pub selector_width: f32,
    pub preview_ui: MapSelectionPreviewUI,
    pub cells: BTreeMap<[usize; 2], SingleWeaponCellUI>,
    cells_until_the_end_of_the_frame: Vec<SingleWeaponCellUI>,
    cells_made: u64,
    pub to_select: Option<Toggle>,
    pub saves: Option<String>,
    max_pages: usize,
    page_index: usize,
    maps_per_page: usize,
    last_played_map: Option<(usize, usize)>,
    last_selected_map: Option<(usize, usize)>,
    saved: Option<SavedMaps>,
    has_saved_data: bool,
}

impl Default for MapSelectionHandler {
    fn default() -> Self {
        Self {
            categories: vec![],
            menu: MapSelectionMenu::default(),
            random_order_maps: false,
            active: false,
            selector: [0.0; 3],
            selector_width: 0.0,
            preview_ui: MapSelectionPreviewUI::default(),
            cells: BTreeMap::new(),
            cells_until_the_end_of_the_frame: vec![],
            cells_made: 0,
            to_select: None,
            saves: None,
            max_pages: 1,
            page_index: 0,
            maps_per_page: MAPS_PER_PAGE,
            last_played_map: None,
            last_selected_map: None,
            saved: None,
            has_saved_data: false,
        }
    }
}

impl MapSelectionHandler {
    pub fn start(
        saved_maps: &str,
        category_tags: &[String],
        menu: MapSelectionMenu,
        level_selection: &LevelSelection,
        local_levels: &[LocalWorkshopWrapper],
    ) -> Result<Self, String> {
        let mut own = Self { menu, ..Self::default() };
        own.get_saved_data(saved_maps)?;
        own.init_map_list(category_tags, level_selection, local_levels);
        own.populate_page();
        own.update_ui_navigation();
        own.update_saved_data();
        own.check_max_pages();
        Ok(own)
    }

    pub fn max_pages(&self) -> usize {
        self.max_pages
    }

    pub fn page_index(&self) -> usize {
        self.page_index
    }

    pub fn maps_on_the_page(&self, category: usize) -> Range<usize> {
        self.categories[category].get_maps_for_page(self.page_index, self.maps_per_page)
    }

    pub(crate) fn has_a_map(&self) -> bool {
        self.categories.iter().any(|category| !category.category_maps.is_empty())
    }

    pub fn get_maps(&self, world: MapWorldsEnum) -> Vec<&SingleMapUI> {
        let category = self.categories.iter().find(|category| category.is_named(world.name()) && category.is_active);
        category.iter().flat_map(|category| &category.category_maps).filter(|map| map.is_locally_active).collect()
    }

    pub fn listen_for_controller_input(&mut self, active_device: Bumpers) {
        if !self.active {
            return;
        }
        if active_device.left_bumper {
            self.on_left_arrow_clicked();
        } else if active_device.right_bumper {
            self.on_right_arrow_clicked();
        } else if active_device.action3 {
            self.on_random_order_maps_toggle_clicked(!self.menu.random_order_maps_toggle);
        }
    }

    pub fn open(&mut self) {
        self.activate();
        self.populate_page();
        self.update_ui_navigation();
    }

    pub fn activate(&mut self) {
        self.active = true;
    }

    pub fn deactivate(&mut self) {
        self.active = false;
    }

    fn get_saved_data(&mut self, saved_maps: &str) -> Result<(), String> {
        if saved_maps.is_empty() {
            self.has_saved_data = false;
            return Ok(());
        }
        let saved: SavedMaps = serde_json::from_str(saved_maps).map_err(|error| error.to_string())?;
        self.has_saved_data = saved.saveable_categories.is_some();
        self.random_order_maps = saved.random_ordered_maps;
        self.menu.random_order_maps_toggle = self.random_order_maps;
        self.saved = Some(saved);
        Ok(())
    }

    fn update_saved_data(&mut self) {
        let saved = self.saved.get_or_insert_default();
        let saveable_categories = saved.saveable_categories.get_or_insert_default();
        if saveable_categories.len() < self.categories.len() {
            *saveable_categories = vec![SaveableCategory::default(); self.categories.len()];
        }
        saved.random_ordered_maps = self.random_order_maps;
        for (category, saveable) in self.categories.iter().zip(saveable_categories) {
            if !category.category_maps.is_empty() {
                *saveable = SaveableCategory {
                    category_active: category.is_active,
                    category_name: category.category_name.clone(),
                    actives: category.category_maps.iter().map(|map| map.is_locally_active).collect(),
                    indexes: category.category_maps.iter().map(|map| map.map_index.clone()).collect(),
                };
            }
        }
        self.saves = serde_json::to_string(saved).ok();
    }

    fn saveable_categories(&self) -> &[SaveableCategory] {
        let saved = self.saved.as_ref().and_then(|saved| saved.saveable_categories.as_deref());
        saved.filter(|_| self.has_saved_data).unwrap_or_default()
    }

    fn get_preset_map_category_from_name(&self, category_name: &str) -> Option<&PresetMapCategoryUI> {
        let world = MapWorldsEnum::parse(category_name)?;
        self.menu.preset_maps.iter().find(|preset| preset.world_enum == world)
    }

    fn check_max_pages(&mut self) {
        let most = self.categories.iter().map(|category| category.category_maps.len()).max().unwrap_or(0);
        self.max_pages = most.div_ceil(self.maps_per_page);
    }

    fn init_map_list(
        &mut self,
        category_tags: &[String],
        level_selection: &LevelSelection,
        local_levels: &[LocalWorkshopWrapper],
    ) {
        for (index, tag) in category_tags.iter().enumerate() {
            let mut category = MapCategoryUI::new(tag, index);
            category.is_active = self.saveable_categories().get(index).is_none_or(|saved| saved.category_active);
            category.category_toggle.is_on = category.is_active;
            let is_active = category.is_active;
            self.add_new_category(category);
            if self.has_saved_data {
                self.update_category_color(index, is_active);
            }
            let preset = self.get_preset_map_category_from_name(tag).cloned();
            let preset = match preset {
                Some(preset) => preset,
                None => match self.find_free_world_enum(tag) {
                    MapWorldsEnum::Max => continue,
                    world_enum => {
                        self.categories[index].change_name(world_enum.name());
                        self.categories[index].text = world_enum.name().to_uppercase();
                        PresetMapCategoryUI { world_enum, maps: vec![] }
                    }
                },
            };
            let maps = if preset.world_enum == MapWorldsEnum::CustomLocal {
                self.maps_on_this_computer(index, local_levels)
            } else {
                self.maps_of_a_world(index, &preset, level_selection.get_levels_with_world(preset.world_enum))
            };
            for map in maps {
                self.categories[index].add_map_to_category(map);
            }
        }
    }

    /// The game also reads the saved path at the level's own place to print it. A level behind the end of the saved ones
    /// fails there, and is on whatever was saved for it.
    fn maps_on_this_computer(&self, category: usize, levels: &[LocalWorkshopWrapper]) -> Vec<SingleMapUI> {
        let saved = self.saveable_categories().get(category);
        let is_on = |place: usize, level: &LocalWorkshopWrapper| {
            let saved = saved.filter(|saved| place < saved.indexes.len())?;
            let found = saved.indexes.iter().position(|index| *index == level.map_path)?;
            saved.actives.get(found).copied()
        };
        let name = MapWorldsEnum::CustomLocal.name();
        let levels = levels.iter().enumerate();
        let as_map = |(place, level): (usize, &LocalWorkshopWrapper)| {
            SingleMapUI::on_this_computer(level.clone(), name, is_on(place, level).unwrap_or(true))
        };
        levels.map(as_map).collect()
    }

    fn maps_of_a_world(&self, category: usize, preset: &PresetMapCategoryUI, levels: &[u32]) -> Vec<SingleMapUI> {
        let saved = self.saveable_categories().get(category);
        let world = preset.world_enum.name();
        let as_map = |(place, level): (usize, &u32)| {
            let map_name =
                preset.maps.get(place).map_or_else(|| format!("{world}{}", place + 1), |map| map.map_name.clone());
            let is_on = saved.and_then(|saved| saved.actives.get(place).copied()).unwrap_or(true);
            SingleMapUI::of_the_game(map_name, world, *level, is_on)
        };
        levels.iter().enumerate().map(as_map).collect()
    }

    pub fn find_free_world_enum(&self, current: &str) -> MapWorldsEnum {
        let is_free = |world: &MapWorldsEnum| {
            !self.categories.iter().any(|category| category.is_named(world.name()) && !category.is_named(current))
        };
        MapWorldsEnum::ALL.into_iter().find(is_free).unwrap_or(MapWorldsEnum::Max)
    }

    pub fn populate_page(&mut self) {
        for category in &mut self.categories {
            let page = category.get_maps_for_page(self.page_index, self.maps_per_page);
            category.category_maps.iter_mut().for_each(|map| map.map_toggle = None);
            category.category_toggle.navigation.select_on_right = None;
            category.category_maps[page].iter_mut().for_each(SingleMapUI::add_toggle);
        }
        self.cells_until_the_end_of_the_frame.extend(std::mem::take(&mut self.cells).into_values());
    }

    pub fn init_the_cells(&mut self, steam: &Steam) -> Vec<SteamRequest> {
        let mut requests = vec![];
        for (category_index, category) in self.categories.iter().enumerate() {
            let shown = category.category_maps.iter().enumerate().filter(|(_, map)| map.map_toggle.is_some());
            for (map_index, map) in shown {
                let cell = self.cells.entry([category_index, map_index]);
                cell.or_insert_with(|| {
                    self.cells_made += 1;
                    SingleWeaponCellUI::init(self.cells_made, map, steam, &mut requests)
                });
            }
        }
        requests
    }

    pub fn wait_for_the_authors(&mut self, steam: &Steam) -> Vec<SteamRequest> {
        let mut requests = vec![];
        let mut leaving = std::mem::take(&mut self.cells_until_the_end_of_the_frame);
        for cell in leaving.iter_mut().chain(self.cells.values_mut()) {
            if cell.waiting_for_love(steam, &mut requests) {
                self.preview_ui.text_updated(cell);
            }
        }
        requests
    }

    pub fn on_preview(&mut self, place: [usize; 2], load_image: impl FnOnce(&[u8]) -> bool) {
        let Some(cell) = self.cells.get(&place) else { return };
        let texture = match cell.image_data.as_deref() {
            None | Some([]) => PreviewTexture::Default,
            Some(image) if load_image(image) => PreviewTexture::Loaded(image.to_vec()),
            Some(_) => return,
        };
        self.preview_ui.assign_new_preview(texture, cell);
    }

    fn find_category_by_name(&mut self, category_name: &str) -> Option<&mut MapCategoryUI> {
        self.categories.iter_mut().find(|category| category.is_named(category_name))
    }

    fn add_new_category(&mut self, new_category: MapCategoryUI) {
        self.categories.push(new_category);
    }

    fn add_new_map(&mut self, category: MapWorldsEnum, new_map: SingleMapUI) {
        if let Some(category) = self.find_category_by_name(category.name()) {
            category.add_map_to_category(new_map);
        }
    }

    fn toggle_category_active(&mut self, category_name: &str, on: bool) -> Option<()> {
        self.find_category_by_name(category_name)?.is_active = on;
        Some(())
    }

    pub fn custom_maps_was_loaded(&mut self, loaded_custom_levels: &[WorkshopMapWrapper]) {
        self.inject_custom_maps(loaded_custom_levels);
        self.check_max_pages();
        self.update_ui_navigation();
    }

    fn inject_custom_maps(&mut self, workshop_maps: &[WorkshopMapWrapper]) {
        const WORLD: MapWorldsEnum = MapWorldsEnum::CustomOnline;
        for level in workshop_maps {
            let saved = self
                .find_index_of_map_index(WORLD, &level.publish_id.to_string())
                .and_then(|(category, map)| self.saveable_categories()[category].actives.get(map).copied());
            let new_map = SingleMapUI::of_the_workshop(level.clone(), WORLD.name(), saved.unwrap_or(true));
            self.add_new_map(WORLD, new_map);
        }
    }

    pub fn find_single_map_by_index(&self, map_index: &str) -> Option<(usize, usize)> {
        self.categories.iter().enumerate().find_map(|(category, own)| {
            own.category_maps.iter().position(|map| map.map_index == map_index).map(|map| (category, map))
        })
    }

    pub fn get_random_level(
        &mut self,
        random: &mut UnityRandom,
        must_be_active: bool,
        blacklist: &[String],
        is_network_match: bool,
    ) -> Option<&SingleMapUI> {
        let list = self.maps_to_draw_from(must_be_active, blacklist, is_network_match);
        if list.is_empty() {
            return must_be_active.then(|| self.get_random_level(random, false, blacklist, is_network_match))?;
        }
        let drawn = random.range(0, list.len() as i32) as usize;
        let place = if self.random_order_maps { drawn } else { self.next_in_order(&list).unwrap_or(drawn) };
        let (category, map) = list[place];
        self.last_played_map = Some((category, map));
        Some(&self.categories[category].category_maps[map])
    }

    fn maps_to_draw_from(
        &self,
        must_be_active: bool,
        blacklist: &[String],
        is_network_match: bool,
    ) -> Vec<(usize, usize)> {
        let is_kept_out = |category: &MapCategoryUI| {
            must_be_active && !category.is_active
                || is_network_match && category.is_named(MapWorldsEnum::CustomLocal.name())
        };
        let is_in =
            |map: &SingleMapUI| (map.is_locally_active || !must_be_active) && !blacklist.contains(&map.map_index);
        let categories = self.categories.iter().enumerate().filter(|(_, category)| !is_kept_out(category));
        let maps = categories.flat_map(|(index, category)| {
            category.category_maps.iter().enumerate().filter(|(_, map)| is_in(map)).map(move |(map, _)| (index, map))
        });
        maps.collect()
    }

    fn next_in_order(&self, list: &[(usize, usize)]) -> Option<usize> {
        const LOOKS_AT: usize = 1000;
        let Some(played) = self.last_played_map else { return Some(0) };
        let place_of = |map: &(usize, usize)| list.iter().position(|own| own == map);
        if let Some(place) = place_of(&played) {
            return Some((place + 1) % list.len());
        }
        let (category, map) = played;
        let count = self.categories.len();
        let maps_of =
            |category: usize| (0..self.categories[category].category_maps.len()).map(move |map| (category, map));
        let after_it = maps_of(category).skip(map + 1);
        let around = (category + 1..).flat_map(|category| maps_of(category % count));
        after_it.chain(around).take(LOOKS_AT).find_map(|map| place_of(&map))
    }

    pub fn select_ui(&mut self, toggle: Toggle, [x, y, z]: [f32; 3], width: f32, used_keyboard: bool) {
        const OUT_OF_SIGHT: f32 = -1000.0;
        const BELOW: f32 = 0.4;
        let y = if used_keyboard { OUT_OF_SIGHT } else { y - BELOW };
        (self.selector, self.selector_width) = ([x, y, z], width);
        if let Toggle::Map(category, map) = toggle {
            self.last_selected_map = Some((category, map));
        }
    }

    pub fn on_single_map_toggle(&mut self, category: usize, map: usize) {
        let own = &mut self.categories[category].category_maps[map];
        let Some(map_toggle) = &mut own.map_toggle else { return };
        map_toggle.is_on = !map_toggle.is_on;
        let (map_index, is_on) = (own.map_index.clone(), map_toggle.is_on);
        self.toggle_map_active(&map_index, is_on);
        self.update_saved_data();
    }

    fn toggle_map_active(&mut self, map_index: &str, is_on: bool) {
        if let Some((category, map)) = self.find_single_map_by_index(map_index) {
            self.categories[category].category_maps[map].is_locally_active = is_on;
        }
    }

    pub fn on_map_category_toggle(&mut self, category: usize) -> Option<()> {
        let MapCategoryUI { category_toggle, text, .. } = &mut self.categories[category];
        category_toggle.is_on = !category_toggle.is_on;
        let (text, is_on) = (text.clone(), category_toggle.is_on);
        self.toggle_category_active(&text, is_on)?;
        self.update_category_color(category, is_on);
        self.update_saved_data();
        Some(())
    }

    fn update_category_color(&mut self, category: usize, is_on: bool) {
        let color = if is_on { self.menu.category_active_color } else { self.menu.category_deactive_color };
        self.categories[category].panel_color = Some(color);
    }

    pub fn on_deselect(&mut self, [x, _, z]: [f32; 3]) {
        const OUT_OF_SIGHT: f32 = 1000.0;
        self.selector = [x, OUT_OF_SIGHT, z];
    }

    pub fn on_random_order_maps_toggle_clicked(&mut self, is_on: bool) {
        self.menu.random_order_maps_toggle = is_on;
        self.random_order_maps = is_on;
        self.update_saved_data();
    }

    pub fn on_right_arrow_clicked(&mut self) {
        self.increment_index();
        self.index_was_updated();
    }

    fn index_was_updated(&mut self) {
        self.populate_page();
        self.update_ui_navigation();
    }

    pub fn update_ui_navigation(&mut self) {
        let count = self.categories.len();
        let pages: Vec<Range<usize>> = self
            .categories
            .iter()
            .map(|category| category.get_maps_for_page(self.page_index, self.maps_per_page))
            .collect();
        let toggle = |own: &Self, category: usize, map: usize| {
            own.categories[category].category_maps[map].map_toggle.map(|_| Toggle::Map(category, map))
        };
        for (category, page) in pages.iter().enumerate() {
            if page.is_empty() {
                continue;
            }
            let first = toggle(self, category, page.start);
            self.categories[category].category_toggle.navigation.select_on_right = first;
            for map in page.clone() {
                let Some(ToggleUI { is_on, mut navigation }) = self.categories[category].category_maps[map].map_toggle
                else {
                    continue;
                };
                let beside = |other: usize| {
                    let Range { start, end } = pages[other];
                    (start < end).then(|| toggle(self, other, (start + map - page.start).min(end - 1)))
                };
                if let Some(below) = beside((category + 1) % count) {
                    navigation.select_on_down = below;
                }
                if let Some(above) = beside((category + count - 1) % count) {
                    navigation.select_on_up = above;
                }
                let is_first = map == page.start;
                navigation.select_on_left =
                    if is_first { Some(Toggle::Category(category)) } else { toggle(self, category, map - 1) };
                if map + 1 < page.end {
                    navigation.select_on_right = toggle(self, category, map + 1);
                }
                self.categories[category].category_maps[map].map_toggle = Some(ToggleUI { is_on, navigation });
            }
        }
        if let Some((category, map)) = self.last_selected_map {
            let name = &self.categories[category].category_maps[map].category_name;
            let own = self.categories.iter().position(|category| category.is_named(name));
            self.to_select = own.map(Toggle::Category);
        }
    }

    pub fn on_left_arrow_clicked(&mut self) {
        self.decrement_index();
    }

    fn increment_index(&mut self) {
        self.page_index += 1;
        if self.page_index >= self.max_pages {
            self.page_index = self.max_pages.saturating_sub(1);
        } else {
            self.index_was_updated();
        }
    }

    fn decrement_index(&mut self) {
        if self.page_index > 0 {
            self.page_index -= 1;
            self.index_was_updated();
        }
    }

    fn find_index_of_map_index(&self, category_enum: MapWorldsEnum, map_index: &str) -> Option<(usize, usize)> {
        let category = self.find_saved_category_by_name(category_enum)?;
        let indexes = &self.saveable_categories()[category].indexes;
        indexes.iter().position(|index| index == map_index).map(|map| (category, map))
    }

    fn find_saved_category_by_name(&self, category_enum: MapWorldsEnum) -> Option<usize> {
        let is_it = |category: &SaveableCategory| category.category_name.eq_ignore_ascii_case(category_enum.name());
        self.saveable_categories().iter().position(is_it)
    }

    pub fn disable_category(&mut self, custom_local: MapWorldsEnum) {
        if let Some(category) = self.find_category_by_name(custom_local.name()) {
            category.is_active = false;
        }
    }
}
