use std::collections::VecDeque;

use sf_maps::MapPack;

use crate::settings::Settings;

const ROUNDS_BEFORE_A_REPEAT: usize = 6;
const TRIES: usize = 8;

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

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.maps.iter().map(|(_, name)| name.as_str())
    }

    pub fn name(&self, scene: u32) -> Option<&str> {
        self.maps.iter().find(|(map, _)| *map == scene).map(|(_, name)| name.as_str())
    }
}
