use sf_maps::MapPack;
use sf_maps::UnityRandom;

/// The scene names every category alike, so the game gives them the names of its worlds in the order of its own list.
const MAP_WORLDS: [&str; 10] =
    ["Woods", "Desert", "Factory", "Castle", "Winter", "Laser", "Western", "Lava", "Xmas", "Halloween"];

#[derive(Clone, Debug)]
pub struct SingleMap {
    pub scene: u32,
    pub is_locally_active: bool,
}

#[derive(Clone, Debug)]
pub struct MapCategory {
    pub name: &'static str,
    pub is_active: bool,
    pub maps: Vec<SingleMap>,
}

#[derive(Clone, Debug)]
pub struct MapSelectionHandler {
    pub categories: Vec<MapCategory>,
    pub random_order_maps: bool,
    last_played_map: Option<u32>,
}

impl MapSelectionHandler {
    pub fn new(pack: &MapPack) -> Self {
        let categories = MAP_WORLDS.iter().map(|name| MapCategory {
            name,
            is_active: true,
            maps: (pack.maps.iter().filter(|map| map.world == *name))
                .map(|map| SingleMap { scene: map.scene, is_locally_active: true })
                .collect(),
        });
        Self { categories: categories.collect(), random_order_maps: false, last_played_map: None }
    }

    pub fn get_random_level(&mut self, random: &mut UnityRandom) -> Option<u32> {
        let list = Some(self.active_maps(true)).filter(|list| !list.is_empty());
        let list = list.unwrap_or_else(|| self.active_maps(false));
        if list.is_empty() {
            return None;
        }
        let drawn = random.range(0, list.len() as i32) as usize;
        let chosen = if self.random_order_maps { drawn } else { self.next_in_order(&list).unwrap_or(drawn) };
        self.last_played_map = Some(list[chosen]);
        self.last_played_map
    }

    fn active_maps(&self, must_be_active: bool) -> Vec<u32> {
        let categories = self.categories.iter().filter(|category| category.is_active || !must_be_active);
        let maps = categories.flat_map(|category| &category.maps);
        maps.filter(|map| map.is_locally_active || !must_be_active).map(|map| map.scene).collect()
    }

    fn next_in_order(&self, list: &[u32]) -> Option<usize> {
        let Some(played) = self.last_played_map else { return Some(0) };
        if let Some(place) = list.iter().position(|scene| *scene == played) {
            return Some((place + 1) % list.len());
        }
        let everything = self.active_maps(false);
        let place = everything.iter().position(|scene| *scene == played)?;
        let mut after = everything.iter().cycle().skip(place + 1).take(everything.len());
        after.find_map(|next| list.iter().position(|scene| scene == next))
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{GameMap, MapPack, UnityRandom};

    use super::MapSelectionHandler;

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
}
