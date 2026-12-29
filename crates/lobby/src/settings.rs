use std::path::PathBuf;

use serde::Deserialize;

const HEALTH_CHOICES: [u16; 7] = [100, 200, 300, 1, 25, 50, 75];

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub code: String,
    pub players: u8,
    pub spectators: u8,
    pub health: u16,
    pub regeneration: bool,
    pub weapon_drops: WeaponDrops,
    pub weapons: Vec<String>,
    pub maps: Vec<String>,
    pub comp: Option<Comp>,
    pub enforce_checks: bool,
    pub kick_impossible_kills: bool,
    pub minimum_client: String,
    pub is_local: bool,
    pub round_end_delay: f64,
    pub next_match_delay: f64,
    pub snapshots_per_second: f64,
    pub admin_steam_ids: Vec<u64>,
    pub admin_password: Option<String>,
    pub record: bool,
    pub replays_of: Option<String>,
    pub replay_directory: PathBuf,
    pub replay_megabytes: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            code: "MAIN".into(),
            players: 4,
            spectators: 0,
            health: HEALTH_CHOICES[0],
            regeneration: false,
            weapon_drops: WeaponDrops::Normal,
            weapons: vec![],
            maps: vec![],
            comp: None,
            enforce_checks: false,
            kick_impossible_kills: false,
            minimum_client: "0.7.0".into(),
            is_local: false,
            round_end_delay: 0.5,
            next_match_delay: 2.0,
            snapshots_per_second: 60.0,
            admin_steam_ids: vec![],
            admin_password: None,
            record: true,
            replays_of: None,
            replay_directory: "replays".into(),
            replay_megabytes: 2048,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponDrops {
    Normal,
    High,
    None,
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompSpawns {
    Alternate,
    Random,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Comp {
    pub first_to: u32,
    pub sets: u32,
    pub spawns: CompSpawns,
    pub equalize_ping: bool,
    pub equalize_at_most_ms: f64,
}

impl Default for Comp {
    fn default() -> Self {
        Self { first_to: 25, sets: 2, spawns: CompSpawns::Alternate, equalize_ping: true, equalize_at_most_ms: 100.0 }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        let code_ok = (1..=16).contains(&self.code.len())
            && self.code.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
        if !code_ok {
            return Err(format!("lobby code {:?} must be 1 to 16 of A-Z and 0-9", self.code));
        }
        if !(1..=4).contains(&self.players) || self.players + self.spectators > 4 {
            return Err(format!("{}: players and spectators must fit the game's 4 slots", self.code));
        }
        if !HEALTH_CHOICES.contains(&self.health) {
            return Err(format!("{}: health {} is not one of {HEALTH_CHOICES:?}", self.code, self.health));
        }
        if !(10.0..=120.0).contains(&self.snapshots_per_second) {
            return Err(format!("{}: snapshots_per_second must be 10 to 120", self.code));
        }
        Ok(())
    }

    pub fn seats(&self) -> u8 {
        self.players + self.spectators
    }

    pub fn game_options(&self) -> [u8; 4] {
        let health = HEALTH_CHOICES.iter().position(|choice| *choice == self.health).unwrap_or(0) as u8;
        [0, health, u8::from(self.regeneration), self.weapon_drops as u8]
    }
}

impl WeaponDrops {
    pub fn first_delay(self, random: &mut fastrand::Rng) -> f64 {
        let (shortest, longest) = match self {
            Self::High => (0.5, 1.0),
            Self::Low => (4.0, 8.0),
            Self::Normal | Self::None => (2.0, 4.0),
        };
        shortest + random.f64() * (longest - shortest)
    }

    pub fn next_delay(self, random: &mut fastrand::Rng) -> f64 {
        let (shortest, longest) = match self {
            Self::High => (3.0, 5.0),
            Self::Low => (8.0, 12.0),
            Self::Normal | Self::None => (5.0, 8.0),
        };
        shortest + random.f64() * (longest - shortest)
    }
}
