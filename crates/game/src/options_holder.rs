use std::collections::BTreeMap;

use sf_characters::HealthOptions;

pub const AVAILABLE_FRAMERATES: [u32; 6] = [60, 75, 120, 144, 240, 0];
const HEALTH_CHOICES: [u16; 7] = [100, 200, 300, 1, 25, 50, 75];

pub type Preferences = BTreeMap<String, i32>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeaponsSpawn {
    #[default]
    Normal,
    Often,
    Never,
    Seldom,
    Unknown(u8),
}

impl WeaponsSpawn {
    pub fn from_index(index: u8) -> Self {
        match index {
            0 => Self::Normal,
            1 => Self::Often,
            2 => Self::Never,
            3 => Self::Seldom,
            other => Self::Unknown(other),
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Often => 1,
            Self::Never => 2,
            Self::Seldom => 3,
            Self::Unknown(index) => index,
        }
    }

    pub fn first(self) -> Option<[f32; 2]> {
        match self {
            Self::Normal => Some([2.0, 4.0]),
            Self::Often => Some([0.5, 1.0]),
            Self::Never | Self::Unknown(_) => None,
            Self::Seldom => Some([4.0, 8.0]),
        }
    }

    pub fn next(self) -> Option<[f32; 2]> {
        match self {
            Self::Normal => Some([5.0, 8.0]),
            Self::Often => Some([3.0, 5.0]),
            Self::Never | Self::Unknown(_) => None,
            Self::Seldom => Some([8.0, 12.0]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonStaticOptions {
    pub vsync_count: u8,
    pub antialiasing: bool,
    pub show_wins: bool,
    pub target_frame_rate: Option<u32>,
    pub resolution: Option<[u32; 2]>,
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
    pub health: HealthOptions,
    pub hp_index: u8,
    pub regen: i32,
    pub vsync: i32,
    pub show_wins: i32,
    pub aa: i32,
    pub resolution_index: i32,
    pub fullscreen: i32,
    pub framerate: i32,
    last_sent_options_data: Option<[u8; 4]>,
}

impl Default for OptionsHolder {
    fn default() -> Self {
        Self {
            master_volume: 0,
            sfx_volume: 0,
            music_volume: 0,
            shake: 0,
            chat: 0,
            pickup: 0,
            ping: 0,
            bots: 0,
            maps: 0,
            weapons_spawn: WeaponsSpawn::Normal,
            health: HealthOptions::default(),
            hp_index: 0,
            regen: 0,
            vsync: 0,
            show_wins: 0,
            aa: 0,
            resolution_index: 0,
            fullscreen: 0,
            framerate: 0,
            last_sent_options_data: None,
        }
    }
}

impl OptionsHolder {
    pub fn available_framerates() -> &'static [u32; 6] {
        &AVAILABLE_FRAMERATES
    }

    pub fn start(&mut self, preferences: &mut Preferences, resolutions: &[[u32; 2]]) -> Option<NonStaticOptions> {
        self.check_options(preferences, resolutions)
    }

    pub fn check_options(
        &mut self,
        preferences: &mut Preferences,
        resolutions: &[[u32; 2]],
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
        self.weapons_spawn = WeaponsSpawn::from_index(preference(preferences, "weaponSpawns", 0) as u8);
        self.aa = preference(preferences, "AA", 0);
        self.vsync = preference(preferences, "Vsync", 0);
        self.show_wins = preference(preferences, "Show Wins", 0);
        self.resolution_index = preferences.get("Resolution").copied().unwrap_or(-1);
        self.fullscreen = preference(preferences, "Fullscreen", 0);
        self.framerate = preference(preferences, "Framerate", 60);
        let applied = self.set_non_static(preferences, resolutions);
        self.hp_index = preference(preferences, "HP", 0) as u8;
        if let Some(health) = health_choice(self.hp_index) {
            self.health.hp = f32::from(health);
        }
        self.regen = preference(preferences, "Regen", 0);
        self.health.regenerates = self.regen != 0;
        applied
    }

    pub fn set_non_static(
        &mut self,
        preferences: &mut Preferences,
        resolutions: &[[u32; 2]],
    ) -> Option<NonStaticOptions> {
        let vsync_count = u8::from(self.vsync != 0);
        let antialiasing = self.aa == 0;
        let show_wins = self.show_wins == 1;
        let target_frame_rate =
            usize::try_from(self.framerate).ok().and_then(|index| Self::available_framerates().get(index).copied());
        let mut resolutions = resolutions.to_vec();
        resolutions.sort_by_key(|resolution| resolution[0]);
        resolutions.dedup();
        let Some(&resolution) = usize::try_from(self.resolution_index).ok().and_then(|index| resolutions.get(index))
        else {
            let fallback = resolutions.len().checked_sub(1).map_or(-1, |index| index as i32);
            preferences.insert("Resolution".into(), fallback);
            if resolutions.is_empty() {
                return None;
            }
            return self.check_options(preferences, resolutions.as_slice());
        };
        Some(NonStaticOptions {
            vsync_count,
            antialiasing,
            show_wins,
            target_frame_rate,
            resolution: Some(resolution),
            fullscreen: self.fullscreen == 0,
        })
    }

    pub fn get_options_data(&self, preferences: &Preferences) -> [u8; 4] {
        [self.maps as u8, preference(preferences, "HP", 0) as u8, self.regen as u8, self.weapons_spawn.index()]
    }

    pub fn network_options_changed(&mut self, data: &[u8]) -> Result<(), String> {
        if data.len() < 4 {
            return Err(format!("network options need four bytes, got {}", data.len()));
        }
        self.maps = i32::from(data[0]);
        self.hp_index = data[1];
        self.health.hp = health_choice(self.hp_index).map_or(f32::from(self.hp_index), f32::from);
        self.regen = i32::from(data[2]);
        self.health.regenerates = self.regen != 0;
        self.weapons_spawn = WeaponsSpawn::from_index(data[3]);
        Ok(())
    }

    pub fn send_options_over_network(&mut self, preferences: &Preferences, is_server: bool) -> Option<[u8; 4]> {
        if !is_server {
            return None;
        }
        let data = self.get_options_data(preferences);
        if self.last_sent_options_data == Some(data) {
            return None;
        }
        self.last_sent_options_data = Some(data);
        Some(data)
    }

    pub fn default_settings(&mut self) {
        self.health.hp = 100.0;
        self.health.regenerates = false;
        self.hp_index = 0;
        self.regen = 0;
        self.weapons_spawn = WeaponsSpawn::Normal;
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

fn health_choice(index: u8) -> Option<u16> {
    HEALTH_CHOICES.get(usize::from(index)).copied()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{AVAILABLE_FRAMERATES, OptionsHolder, Preferences, WeaponsSpawn};

    fn preferences() -> Preferences {
        BTreeMap::from([
            ("Master".into(), 2),
            ("SFX".into(), 3),
            ("Music".into(), 4),
            ("Shake".into(), 5),
            ("Bots".into(), 9),
            ("Auto Pickup".into(), 1),
            ("Chat".into(), 1),
            ("Ping".into(), 1),
            ("Maps".into(), 2),
            ("weaponSpawns".into(), 1),
            ("AA".into(), 1),
            ("Vsync".into(), 1),
            ("Show Wins".into(), 1),
            ("Resolution".into(), 1),
            ("Fullscreen".into(), 0),
            ("Framerate".into(), 2),
            ("HP".into(), 3),
            ("Regen".into(), 1),
        ])
    }

    #[test]
    fn preferences_map_to_the_game_values_and_display_settings() {
        let mut options = OptionsHolder::default();
        let mut preferences = preferences();
        let applied = options.check_options(&mut preferences, &[[800, 600], [1280, 720], [1280, 720]]).unwrap();
        assert_eq!((options.master_volume, options.sfx_volume, options.music_volume, options.shake), (10, 20, 30, 40));
        assert_eq!((options.bots, options.maps, options.weapons_spawn), (0, 2, WeaponsSpawn::Often));
        assert_eq!((options.health.hp, options.health.regenerates), (1.0, true));
        assert_eq!(preferences.get("HasChangedLevelPref"), Some(&1));
        assert_eq!(applied.vsync_count, 1);
        assert!(!applied.antialiasing && applied.show_wins && applied.fullscreen);
        assert_eq!(applied.target_frame_rate, Some(AVAILABLE_FRAMERATES[2]));
        assert_eq!(applied.resolution, Some([1280, 720]));
    }

    #[test]
    fn network_bytes_keep_raw_indices_and_map_health() {
        let mut options = OptionsHolder::default();
        options.network_options_changed(&[2, 3, 1, 1]).unwrap();
        assert_eq!((options.maps, options.hp_index, options.regen), (2, 3, 1));
        assert_eq!((options.health.hp, options.health.regenerates), (1.0, true));
        assert_eq!(options.weapons_spawn, WeaponsSpawn::Often);
        let preferences = BTreeMap::from([("HP".into(), 3)]);
        assert_eq!(options.get_options_data(&preferences), [2, 3, 1, 1]);
        assert!(options.network_options_changed(&[1, 2]).is_err());
    }

    #[test]
    fn defaults_and_server_send_follow_the_reference() {
        let mut options = OptionsHolder::default();
        options.health.hp = 300.0;
        options.regen = 1;
        options.weapons_spawn = WeaponsSpawn::Seldom;
        options.default_settings();
        assert_eq!((options.health.hp, options.regen, options.weapons_spawn), (100.0, 0, WeaponsSpawn::Normal));
        let preferences = Preferences::new();
        assert_eq!(options.send_options_over_network(&preferences, false), None);
        assert_eq!(options.send_options_over_network(&preferences, true), Some([0, 0, 0, 0]));
        assert_eq!(options.send_options_over_network(&preferences, true), None);
        options.network_map_changed(4);
        assert_eq!(options.maps, 4);
    }

    #[test]
    fn invalid_resolution_uses_the_last_available_and_rechecks() {
        let mut options = OptionsHolder::default();
        let mut preferences = preferences();
        preferences.insert("Resolution".into(), 99);
        let applied = options.check_options(&mut preferences, &[[800, 600], [1280, 720]]).unwrap();
        assert_eq!(preferences.get("Resolution"), Some(&1));
        assert_eq!(applied.resolution, Some([1280, 720]));
    }

    #[test]
    fn unknown_network_values_remain_visible_in_the_payload() {
        let mut options = OptionsHolder::default();
        options.network_options_changed(&[4, 7, 0, 9]).unwrap();
        assert_eq!(options.health.hp, 7.0);
        assert_eq!(options.weapons_spawn, WeaponsSpawn::Unknown(9));
        let preferences = BTreeMap::from([("HP".into(), 7)]);
        assert_eq!(options.get_options_data(&preferences), [4, 7, 0, 9]);
    }
}
