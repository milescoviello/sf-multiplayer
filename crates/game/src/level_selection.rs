use sf_maps::UnityRandom;

use crate::map_selection_handler::MapSelectionHandler;

const STATISTICS_AFTER: u32 = 30;

#[derive(Clone, Debug, Default)]
pub struct LevelSelection {
    completed_levels_since_last_stats: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextLevel {
    Statistics,
    Map(u32),
    CustomMap(usize),
    WorkshopMap(usize),
}

impl LevelSelection {
    pub fn get_next_level(&mut self, maps: &mut MapSelectionHandler, random: &mut UnityRandom) -> Option<NextLevel> {
        self.completed_levels_since_last_stats += 1;
        if self.completed_levels_since_last_stats > STATISTICS_AFTER {
            self.completed_levels_since_last_stats = 0;
            return Some(NextLevel::Statistics);
        }
        maps.get_random_level(random).map(NextLevel::Map)
    }
}
