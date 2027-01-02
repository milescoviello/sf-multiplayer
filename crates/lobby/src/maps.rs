use std::collections::VecDeque;

use sf_maps::{MapPack, Source};

use crate::settings::Settings;

const ROUNDS_BEFORE_A_REPEAT: usize = 6;
const TRIES: usize = 8;

pub struct MapWrapper {
    pub map_type: u8,
    pub map_data: Vec<u8>,
}

impl MapWrapper {
    pub fn of(scene: u32, pack: &MapPack) -> Self {
        const LANDFALL: u8 = 0;
        const CUSTOM_ONLINE: u8 = 2;
        match pack.maps.iter().find(|map| map.scene == scene).and_then(|map| map.source.as_ref()) {
            Some(Source::Workshop(item)) => Self { map_type: CUSTOM_ONLINE, map_data: item.to_le_bytes().to_vec() },
            _ => Self { map_type: LANDFALL, map_data: scene.to_le_bytes().to_vec() },
        }
    }

    pub fn first_number(&self) -> u32 {
        self.map_data.first_chunk().map_or(0, |bytes| u32::from_le_bytes(*bytes))
    }
}

pub fn plain(name: &str) -> String {
    name.replace(' ', "").to_lowercase()
}

pub fn matches(wanted: &str, category: &str, name: &str) -> bool {
    match wanted.split_once(':') {
        Some((wanted_category, wanted)) => plain(wanted_category) == plain(category) && plain(wanted) == plain(name),
        None => plain(wanted) == plain(name),
    }
}

pub struct Rotation {
    maps: Vec<(u32, String)>,
    recent: VecDeque<u32>,
}

impl Rotation {
    pub fn new(settings: &Settings, pack: &MapPack) -> Result<Self, String> {
        let mut maps = Vec::new();
        if settings.maps.is_empty() {
            maps.extend(pack.maps.iter().map(|map| (map.scene, map.name.clone())));
        }
        for wanted in &settings.maps {
            let Some(map) = pack.maps.iter().find(|map| matches(wanted, &map.world, &map.name)) else {
                return Err(format!("{}: there is no map {wanted}", settings.code));
            };
            maps.push((map.scene, map.name.clone()));
        }
        if maps.is_empty() {
            return Err(format!("{}: the rotation has no maps", settings.code));
        }
        Ok(Self { maps, recent: VecDeque::new() })
    }

    pub fn next(&mut self, random: &mut fastrand::Rng) -> u32 {
        let mut pick = || self.maps[random.usize(..self.maps.len())].0;
        let mut scene = pick();
        for _ in 0..TRIES {
            if !self.recent.contains(&scene) {
                break;
            }
            scene = pick();
        }
        self.recent.push_back(scene);
        if self.recent.len() > ROUNDS_BEFORE_A_REPEAT {
            self.recent.pop_front();
        }
        scene
    }

    pub fn find(&self, wanted: &str) -> Option<u32> {
        let number: Option<u32> = wanted.parse().ok();
        self.maps.iter().find(|(scene, name)| number == Some(*scene) || plain(name) == plain(wanted)).map(|map| map.0)
    }

    pub fn workshop_items(&self, pack: &MapPack) -> Vec<u64> {
        let scenes = self.maps.iter().map(|(scene, _)| scene);
        let sources = scenes.filter_map(|scene| pack.maps.iter().find(|map| map.scene == *scene)?.source.as_ref());
        sources.filter_map(|source| if let Source::Workshop(item) = source { Some(*item) } else { None }).collect()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.maps.iter().map(|(_, name)| name.as_str())
    }

    pub fn name(&self, scene: u32) -> Option<&str> {
        self.maps.iter().find(|(map, _)| *map == scene).map(|(_, name)| name.as_str())
    }
}
