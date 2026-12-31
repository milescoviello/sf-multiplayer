use std::collections::BTreeMap;

use sf_characters::HealthOptions;
use sf_runtime::sort;

use crate::multiplayer_manager::MultiplayerManager;

pub const AVAILABLE_FRAMERATES: [u32; 6] = [60, 75, 120, 144, 240, 0];
const HEALTH_CHOICES: [i32; 7] = [100, 200, 300, 1, 25, 50, 75];

pub type Preferences = BTreeMap<String, i32>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponsSpawn(pub i32);

impl WeaponsSpawn {
    pub const NORMAL: Self = Self(0);
    pub const OFTEN: Self = Self(1);
    pub const NEVER: Self = Self(2);
    pub const SELDOM: Self = Self(3);

    pub fn first(self) -> Option<[f32; 2]> {
        match self {
            Self::NORMAL => Some([2.0, 4.0]),
            Self::OFTEN => Some([0.5, 1.0]),
            Self::SELDOM => Some([4.0, 8.0]),
            _ => None,
        }
    }

    pub fn next(self) -> Option<[f32; 2]> {
        match self {
            Self::NORMAL => Some([5.0, 8.0]),
            Self::OFTEN => Some([3.0, 5.0]),
            Self::SELDOM => Some([8.0, 12.0]),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonStaticOptions {
    pub vsync_count: u8,
    pub antialiasing: bool,
    pub show_wins: bool,
    pub target_frame_rate: Option<u32>,
    pub resolution: Resolution,
    pub fullscreen: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct OptionsHolder {
    pub master_volume: i32,
    pub sfx_volume: i32,
    pub music_volume: i32,
    pub shake: i32,
    pub chat: i32,
    pub pickup: i32,
    pub ping: i32,
    pub bots: i32,
    pub maps: i32,
    pub weapons_spawn: WeaponsSpawn,
    pub hp: i32,
    pub regen: i32,
    pub vsync: i32,
    pub show_wins: i32,
    pub aa: i32,
    pub resolution_index: i32,
    pub fullscreen: i32,
    pub framerate: i32,
}

impl Default for OptionsHolder {
    fn default() -> Self {
        let mut own = Self {
            master_volume: 0,
            sfx_volume: 0,
            music_volume: 0,
            shake: 0,
            chat: 0,
            pickup: 0,
            ping: 0,
            bots: 0,
            maps: 0,
            weapons_spawn: WeaponsSpawn::NORMAL,
            hp: 0,
            regen: 0,
            vsync: 0,
            show_wins: 0,
            aa: 0,
            resolution_index: 0,
            fullscreen: 0,
            framerate: 0,
        };
        own.check_options(&mut Preferences::new(), &[], &mut None);
        own
    }
}

pub fn target_frame_rate(framerate: i32) -> Option<u32> {
    usize::try_from(framerate).ok().and_then(|index| AVAILABLE_FRAMERATES.get(index).copied())
}

impl OptionsHolder {
    pub fn check_options(
        &mut self,
        preferences: &mut Preferences,
        resolutions: &[Resolution],
        network: &mut Option<&mut MultiplayerManager>,
    ) -> Option<NonStaticOptions> {
        self.master_volume = volume(preference(preferences, "Master", 0)).unwrap_or(self.master_volume);
        self.sfx_volume = volume(preference(preferences, "SFX", 0)).unwrap_or(self.sfx_volume);
        self.shake = volume(preference(preferences, "Shake", 0)).unwrap_or(self.shake);
        self.music_volume = volume(preference(preferences, "Music", 0)).unwrap_or(self.music_volume);
        self.bots = bots(preference(preferences, "Bots", 0)).unwrap_or(self.bots);
        self.pickup = preference(preferences, "Auto Pickup", 0);
        self.chat = preference(preferences, "Chat", 0);
        self.ping = preference(preferences, "Ping", 0);
        self.maps = preference(preferences, "Maps", 0);
        if self.maps != 0 {
            preferences.insert("HasChangedLevelPref".into(), 1);
        }
        self.weapons_spawn = WeaponsSpawn(preference(preferences, "weaponSpawns", 0));
        self.aa = preference(preferences, "AA", 0);
        self.vsync = preference(preferences, "Vsync", 0);
        self.show_wins = preference(preferences, "Show Wins", 0);
        self.resolution_index = preferences.get("Resolution").copied().unwrap_or(-1);
        self.fullscreen = preference(preferences, "Fullscreen", 0);
        self.framerate = preference(preferences, "Framerate", 60);
        let applied = self.set_non_static(preferences, resolutions, network);
        self.hp = health_choice(preference(preferences, "HP", 0)).unwrap_or(self.hp);
        self.regen = preference(preferences, "Regen", 0);
        if let Some(manager) = network {
            self.send_options_over_network(preferences, manager);
        }
        applied
    }

    fn set_non_static(
        &mut self,
        preferences: &mut Preferences,
        resolutions: &[Resolution],
        network: &mut Option<&mut MultiplayerManager>,
    ) -> Option<NonStaticOptions> {
        let mut applied = NonStaticOptions {
            vsync_count: u8::from(self.vsync != 0),
            antialiasing: self.aa == 0,
            show_wins: self.show_wins == 1,
            target_frame_rate: target_frame_rate(self.framerate),
            resolution: Resolution::default(),
            fullscreen: self.fullscreen == 0,
        };
        let list = Self::sorted_resolutions(resolutions);
        let chosen = usize::try_from(self.resolution_index).ok().and_then(|index| list.get(index));
        if let Some(resolution) = chosen {
            applied.resolution = *resolution;
            return Some(applied);
        }
        preferences.insert("Resolution".into(), list.len() as i32 - 1);
        if list.is_empty() { None } else { self.check_options(preferences, resolutions, network) }
    }

    pub fn sorted_resolutions(resolutions: &[Resolution]) -> Vec<Resolution> {
        let mut list: Vec<Resolution> = Vec::new();
        for resolution in resolutions {
            if !list.contains(resolution) {
                list.push(*resolution);
            }
        }
        sort(&mut list, &|one, other| one.width.cmp(&other.width));
        list
    }

    pub fn get_options_data(&self, preferences: &Preferences) -> [u8; 4] {
        [self.maps as u8, preference(preferences, "HP", 0) as u8, self.regen as u8, self.weapons_spawn.0 as u8]
    }

    pub fn network_options_changed(&mut self, data: &[u8]) -> Option<()> {
        let [maps, hp, regen, weapons_spawn] = *data.first_chunk()?;
        self.maps = maps.into();
        self.regen = regen.into();
        self.weapons_spawn = WeaponsSpawn(weapons_spawn.into());
        self.hp = health_choice(hp.into()).unwrap_or(hp.into());
        Some(())
    }

    pub fn health(&self) -> HealthOptions {
        HealthOptions { hp: self.hp as f32, regenerates: self.regen == 1 }
    }

    fn send_options_over_network(&self, preferences: &Preferences, manager: &mut MultiplayerManager) {
        if manager.is_server() {
            manager.options_changed(&self.get_options_data(preferences));
        }
    }

    pub fn default_settings(&mut self) {
        (self.hp, self.regen, self.weapons_spawn) = (100, 0, WeaponsSpawn::NORMAL);
    }

    pub fn network_map_changed(&mut self, value: u8) {
        self.maps = i32::from(value);
    }
}

fn preference(preferences: &Preferences, key: &str, default: i32) -> i32 {
    preferences.get(key).copied().unwrap_or(default)
}

fn volume(index: i32) -> Option<i32> {
    match index {
        0 => Some(100),
        1 => Some(0),
        2..=10 => Some((index - 1) * 10),
        _ => None,
    }
}

fn bots(index: i32) -> Option<i32> {
    match index {
        0..=8 => Some(index + 2),
        9 => Some(0),
        10 => Some(1),
        _ => None,
    }
}

fn health_choice(index: i32) -> Option<i32> {
    HEALTH_CHOICES.get(usize::try_from(index).ok()?).copied()
}
