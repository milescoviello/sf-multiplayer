use std::collections::BTreeMap;

use sf_maps::{Levels, UnityRandom};

use crate::map_selection_handler::MapSelectionHandler;
use crate::map_worlds_enum::MapWorldsEnum;
use crate::map_wrapper::{MapType, MapWrapper, write_string};
use crate::options_holder::{OptionsHolder, Preferences};
use crate::single_map_ui::SingleMapUI;
use crate::workshop_map_wrapper::Visibility;
use crate::workshop_maps_loader::WorkshopMapsLoader;

const STATISTICS_AFTER: u32 = 30;
const STATS_MAP_INDEX: u32 = 102;

#[derive(Clone, Debug, Default)]
pub struct LevelSelection {
    pub levels: Levels,
    pub workshop_loader: WorkshopMapsLoader,
    map_images: Vec<(u32, Vec<u8>)>,
    image_dictionary: BTreeMap<u32, Vec<u8>>,
    current_map: usize,
    current_world: usize,
    completed_levels_since_last_stats: u32,
    pub number_of_maps: i32,
    pub force_id: i32,
}

impl LevelSelection {
    pub fn new(levels: Levels) -> Self {
        const FORCED_BEFORE_THE_START: i32 = 89;
        Self { levels, force_id: FORCED_BEFORE_THE_START, ..Self::default() }
    }

    pub fn start(&mut self, level_count: i32, is_editor: bool) {
        const SCENES_WITHOUT_A_MAP: i32 = 2;
        self.number_of_maps = level_count - SCENES_WITHOUT_A_MAP;
        if !is_editor {
            self.force_id = 0;
        }
    }

    pub fn set_new_custom_map_cycle(&self, _: &[u64], log_error: impl FnOnce(&str)) {
        log_error("Nothing here");
    }

    pub fn get_image_data_for_map_with_index(&self, index: u32) -> Vec<u8> {
        let image = self.map_images.iter().find(|(own, _)| *own == index).map(|(_, image)| image);
        image.or_else(|| self.image_dictionary.get(&index)).cloned().unwrap_or_default()
    }

    pub fn add_map_image(&mut self, index: u32, image: Vec<u8>) {
        if let Some(place) = self.map_images.iter().position(|(own, _)| *own == index) {
            self.map_images.remove(place);
        }
        self.map_images.push((index, image));
    }

    pub(crate) fn shows_the_statistics_next(&self, is_network_match: bool) -> bool {
        self.completed_levels_since_last_stats >= STATISTICS_AFTER && !is_network_match
    }

    pub fn remove_all_local_maps_from_workshop_cycle(maps: &mut MapSelectionHandler) {
        maps.disable_category(MapWorldsEnum::CustomLocal);
    }

    pub fn get_all_custom_maps_active(maps: &MapSelectionHandler) -> Vec<u64> {
        let active = maps.get_maps(MapWorldsEnum::CustomOnline);
        active.iter().filter_map(|map| map.map_index.parse().ok()).collect()
    }

    pub fn get_ordered_level(&mut self, options: &mut OptionsHolder, preferences: &Preferences) -> Option<u32> {
        const HAS_CHOSEN_MAPS: &str = "HasChangedLevelPref";
        self.current_map += 1;
        let Levels { forest, desert, factory, castle, winter, western, laser, lava, xmas, halloween, .. } =
            &self.levels;
        let mut result = 1;
        let worlds = [forest, desert, factory, castle, winter, western, laser, lava, xmas];
        for (world, levels) in worlds.into_iter().enumerate() {
            if self.current_world != world {
                continue;
            }
            if self.current_map >= levels.len() {
                (self.current_map, self.current_world) = (0, world + 1);
            }
            result = *levels.get(self.current_map)?;
        }
        if self.current_world == worlds.len() {
            if let Some(level) = halloween.get(self.current_map) {
                return Some(*level);
            }
            (self.current_map, self.current_world) = (0, 0);
            result = *forest.first()?;
            if preferences.get(HAS_CHOSEN_MAPS).is_none_or(|has_chosen| *has_chosen == 0) {
                options.maps = 1;
            }
        }
        Some(result)
    }

    pub fn get_next_level(
        &mut self,
        maps: &mut MapSelectionHandler,
        random: &mut UnityRandom,
        is_network_match: bool,
    ) -> Option<MapWrapper> {
        let shows_the_statistics = self.shows_the_statistics_next(is_network_match);
        self.completed_levels_since_last_stats += 1;
        if shows_the_statistics {
            self.completed_levels_since_last_stats = 0;
            return Some(MapWrapper::of_scene(STATS_MAP_INDEX));
        }
        let mut blacklist = Vec::new();
        if is_network_match {
            blacklist.extend(self.levels.multiplayer_black_list.iter().map(u32::to_string));
            let loaded = &self.workshop_loader.loaded_custom_levels;
            let hidden = loaded.iter().filter(|level| level.visibility != Visibility::Public);
            blacklist.extend(hidden.map(|level| level.publish_id.to_string()));
        }
        let random_level = maps.get_random_level(random, true, &blacklist, is_network_match)?;
        Self::make_map_wrapper_of(random_level)
    }

    pub fn make_map_wrapper_of(map: &SingleMapUI) -> Option<MapWrapper> {
        let map_data = match map.map_type_enum {
            MapType::Landfall => map.map_index.parse::<i32>().ok()?.to_le_bytes().to_vec(),
            MapType::CustomLocal => write_string(&map.map_index)?,
            MapType::CustomOnline => map.map_index.parse::<u64>().ok()?.to_le_bytes().to_vec(),
        };
        Some(MapWrapper { map_type: map.map_type_enum as u8, map_data })
    }

    pub fn get_levels_with_world(&self, world: MapWorldsEnum) -> &[u32] {
        let Levels { forest, desert, factory, castle, winter, western, laser, lava, xmas, halloween, .. } =
            &self.levels;
        match world {
            MapWorldsEnum::Woods => forest,
            MapWorldsEnum::Desert => desert,
            MapWorldsEnum::Factory => factory,
            MapWorldsEnum::Castle => castle,
            MapWorldsEnum::Winter => winter,
            MapWorldsEnum::Laser => laser,
            MapWorldsEnum::Western => western,
            MapWorldsEnum::Lava => lava,
            MapWorldsEnum::Xmas => xmas,
            MapWorldsEnum::Halloween => halloween,
            MapWorldsEnum::CustomLocal | MapWorldsEnum::CustomOnline | MapWorldsEnum::Max => &[],
        }
    }

    pub fn is_downloading_maps(&self) -> bool {
        self.workshop_loader.is_downloading
    }

    pub fn last_map_needed_downloading(&self) -> bool {
        self.workshop_loader.last_map_needed_downloading
    }
}
