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
    pub(crate) fn shows_the_statistics_next(&self) -> bool {
        self.completed_levels_since_last_stats >= STATISTICS_AFTER
    }

    pub fn get_next_level(&mut self, maps: &mut MapSelectionHandler, random: &mut UnityRandom) -> Option<NextLevel> {
        let is_over = self.shows_the_statistics_next();
        self.completed_levels_since_last_stats += 1;
        if is_over {
            self.completed_levels_since_last_stats = 0;
            return Some(NextLevel::Statistics);
        }
        maps.get_random_level(random).map(NextLevel::Map)
    }
}
