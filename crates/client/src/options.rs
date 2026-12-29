use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};

use sf_maps::draw::Art;

use crate::board::Board;
use crate::mixer::Volumes;

const REQUIRED: [Setting; 10] = [
    Setting::Master,
    Setting::Sfx,
    Setting::Music,
    Setting::Resolution,
    Setting::Framerate,
    Setting::Fullscreen,
    Setting::Vsync,
    Setting::Antialiasing,
    Setting::Shake,
    Setting::ShowWins,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Master,
    Sfx,
    Music,
    Resolution,
    Framerate,
    Fullscreen,
    Vsync,
    Antialiasing,
    Shake,
    ShowWins,
    Hp,
    Regen,
    WeaponsSpawn,
    Maps,
    Bots,
    Chat,
    Pickup,
    Ping,
}

impl Setting {
    fn key(self) -> &'static str {
        match self {
            Self::Master => "Master",
            Self::Sfx => "SFX",
            Self::Music => "Music",
            Self::Resolution => "Resolution",
            Self::Framerate => "Framerate",
            Self::Fullscreen => "Fullscreen",
            Self::Vsync => "Vsync",
            Self::Antialiasing => "AA",
            Self::Shake => "Shake",
            Self::ShowWins => "Show Wins",
            Self::Hp => "HP",
            Self::Regen => "Regen",
            Self::WeaponsSpawn => "weaponSpawns",
            Self::Maps => "Maps",
            Self::Bots => "Bots",
            Self::Chat => "Chat",
            Self::Pickup => "Auto Pickup",
            Self::Ping => "Ping",
        }
    }

    fn of(key: &str) -> Option<Self> {
        match key {
            "Master" => Some(Self::Master),
            "SFX" => Some(Self::Sfx),
            "Music" => Some(Self::Music),
            "Resolution" => Some(Self::Resolution),
            "Framerate" => Some(Self::Framerate),
            "Fullscreen" => Some(Self::Fullscreen),
            "Vsync" => Some(Self::Vsync),
            "AA" => Some(Self::Antialiasing),
            "Shake" => Some(Self::Shake),
            "Show Wins" => Some(Self::ShowWins),
            "HP" => Some(Self::Hp),
            "Regen" => Some(Self::Regen),
            "weaponSpawns" => Some(Self::WeaponsSpawn),
            "Maps" => Some(Self::Maps),
            "Bots" => Some(Self::Bots),
            "Chat" => Some(Self::Chat),
            "Auto Pickup" => Some(Self::Pickup),
            "Ping" => Some(Self::Ping),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
struct Row {
    setting: Setting,
    key: String,
    parent: usize,
    button: usize,
    text: usize,
    values: Vec<String>,
    current: Option<usize>,
}

impl Row {
    fn label(&self) -> String {
        self.current.and_then(|index| self.values.get(index)).cloned().unwrap_or_else(|| "DEFAULT".into())
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    rows: Vec<Row>,
    resolutions: Vec<[u32; 2]>,
    path: PathBuf,
}

impl Default for Options {
    fn default() -> Self {
        Self { rows: Vec::new(), resolutions: Vec::new(), path: default_path() }
    }
}

pub(crate) fn config_base() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(Into::into)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(Into::into)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }
}

fn default_path() -> PathBuf {
    std::env::var_os("SF_CLIENT_OPTIONS")
        .map(Into::into)
        .or_else(|| config_base().map(|base| base.join("sf-client/options.json")))
        .unwrap_or_else(|| PathBuf::from("options.json"))
}

fn read_stored(path: &Path) -> Result<BTreeMap<String, i64>, Box<dyn Error>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error.into()),
    }
}

fn default_current(setting: Setting) -> Option<usize> {
    match setting {
        Setting::Resolution | Setting::Framerate => None,
        _ => Some(0),
    }
}

impl Options {
    pub fn load_default(art: &mut Art, board: &mut Board, resolutions: Vec<[u32; 2]>) -> Result<Self, Box<dyn Error>> {
        Self::load(art, board, resolutions, default_path())
    }

    pub fn load(
        art: &mut Art,
        board: &mut Board,
        resolutions: Vec<[u32; 2]>,
        path: PathBuf,
    ) -> Result<Self, Box<dyn Error>> {
        let stored = read_stored(&path)?;
        let mut rows = Vec::new();
        for button in art.option_buttons("Menu")? {
            let Some(setting) = Setting::of(&button.row) else { continue };
            let mut values = button.values;
            if setting == Setting::Resolution && values.is_empty() {
                values = resolutions.iter().map(|[width, height]| format!("{width}x{height}")).collect();
            }
            let current = stored
                .get(&button.row)
                .and_then(|index| usize::try_from(*index).ok())
                .filter(|index| *index < values.len())
                .or_else(|| default_current(setting));
            rows.push(Row {
                setting,
                key: button.row,
                parent: button.parent,
                button: button.button,
                text: button.text,
                values,
                current,
            });
        }
        for setting in REQUIRED {
            if !rows.iter().any(|row| row.setting == setting) {
                return Err(format!("the menu has no {} option", setting.key()).into());
            }
        }
        let options = Self { rows, resolutions, path };
        options.write_labels(board);
        Ok(options)
    }

    pub fn write_labels(&self, board: &mut Board) {
        for row in &self.rows {
            board.write_text(row.text, &row.label());
        }
    }

    fn save(&self) -> Result<(), Box<dyn Error>> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let stored: BTreeMap<String, i64> =
            self.rows.iter().filter_map(|row| row.current.map(|index| (row.key.clone(), index as i64))).collect();
        std::fs::write(&self.path, serde_json::to_string_pretty(&stored)?)?;
        Ok(())
    }

    pub fn cycle(&mut self, setting: Setting, right: bool) -> Result<bool, Box<dyn Error>> {
        let Some(index) = self.rows.iter().position(|row| row.setting == setting) else { return Ok(false) };
        let row = &mut self.rows[index];
        if row.values.is_empty() {
            return Ok(false);
        }
        row.current = Some(match row.current {
            None if right => 0,
            None => row.values.len() - 1,
            Some(current) if right => (current + 1) % row.values.len(),
            Some(current) => (current + row.values.len() - 1) % row.values.len(),
        });
        self.save()?;
        Ok(true)
    }

    pub fn cycle_element(&mut self, element: usize, right: bool) -> Result<bool, Box<dyn Error>> {
        let Some(index) =
            self.rows.iter().position(|row| row.parent == element || row.button == element || row.text == element)
        else {
            return Ok(false);
        };
        let setting = self.rows[index].setting;
        self.cycle(setting, right)
    }

    fn percentage(&self, setting: Setting) -> f32 {
        let Some(row) = self.rows.iter().find(|row| row.setting == setting) else { return 100.0 };
        row.current.and_then(|index| row.values.get(index)).and_then(|value| value.parse().ok()).unwrap_or(100.0)
    }

    pub fn volumes(&self) -> Volumes {
        Volumes {
            master: self.percentage(Setting::Master),
            music: self.percentage(Setting::Music),
            effects: self.percentage(Setting::Sfx),
        }
    }

    pub fn shake(&self) -> f32 {
        self.percentage(Setting::Shake) / 100.0
    }

    pub fn framerate(&self) -> u32 {
        let Some(row) = self.rows.iter().find(|row| row.setting == Setting::Framerate) else { return 60 };
        let Some(index) = row.current else { return 60 };
        let Some(value) = row.values.get(index) else { return 60 };
        if value == "OFF" { 0 } else { value.parse().unwrap_or(60) }
    }

    pub fn lift_the_limits(&mut self) {
        for row in &mut self.rows {
            match row.setting {
                Setting::Vsync => row.current = Some(0),
                Setting::Framerate => row.current = row.values.iter().position(|value| value == "OFF"),
                _ => {}
            }
        }
    }

    pub fn preferences(&self) -> BTreeMap<String, i32> {
        self.rows.iter().filter_map(|row| row.current.map(|index| (row.key.clone(), index as i32))).collect()
    }

    pub fn resolutions(&self) -> &[[u32; 2]] {
        &self.resolutions
    }

    pub fn resolution(&self) -> Option<[u32; 2]> {
        let row = self.rows.iter().find(|row| row.setting == Setting::Resolution)?;
        self.resolutions.get(row.current?).copied()
    }

    pub fn fullscreen(&self) -> bool {
        self.rows.iter().find(|row| row.setting == Setting::Fullscreen).is_none_or(|row| row.current != Some(1))
    }

    pub fn vsync(&self) -> bool {
        self.rows.iter().find(|row| row.setting == Setting::Vsync).is_some_and(|row| row.current == Some(1))
    }

    pub fn antialiasing(&self) -> bool {
        self.rows.iter().find(|row| row.setting == Setting::Antialiasing).is_none_or(|row| row.current != Some(1))
    }

    pub fn show_wins(&self) -> bool {
        self.rows.iter().find(|row| row.setting == Setting::ShowWins).is_some_and(|row| row.current == Some(1))
    }
}

#[cfg(test)]
mod tests {
    use super::{Options, Row, Setting};

    fn row(setting: Setting, key: &str, values: &[&str], current: Option<usize>) -> Row {
        Row {
            setting,
            key: key.into(),
            parent: 0,
            button: 0,
            text: 0,
            values: values.iter().map(|value| (*value).into()).collect(),
            current,
        }
    }

    fn options(rows: Vec<Row>) -> Options {
        Options {
            rows,
            resolutions: vec![[800, 600], [1280, 720]],
            path: std::env::temp_dir().join(format!("sf-options-{}-{}", std::process::id(), fastrand::u64(..))),
        }
    }

    #[test]
    fn cycling_wraps_and_persists_indices() {
        let mut options = options(vec![row(Setting::Master, "Master", &["100", "0", "10"], Some(0))]);
        assert!(options.cycle(Setting::Master, false).unwrap());
        assert_eq!(options.rows[0].current, Some(2));
        assert!(options.cycle(Setting::Master, true).unwrap());
        assert_eq!(options.rows[0].current, Some(0));
        let stored = super::read_stored(&options.path).unwrap();
        assert_eq!(stored.get("Master"), Some(&0));
        std::fs::remove_file(options.path).unwrap();
    }

    #[test]
    fn default_resolution_and_framerate_start_as_default() {
        let mut options = options(vec![
            row(Setting::Resolution, "Resolution", &["800x600", "1280x720"], None),
            row(Setting::Framerate, "Framerate", &["60", "75", "OFF"], None),
        ]);
        assert_eq!(options.rows[0].label(), "DEFAULT");
        assert_eq!(options.rows[1].label(), "DEFAULT");
        assert_eq!(options.framerate(), 60);
        assert!(options.cycle(Setting::Resolution, true).unwrap());
        assert_eq!(options.resolution(), Some([800, 600]));
        assert!(options.cycle(Setting::Framerate, false).unwrap());
        assert_eq!(options.framerate(), 0);
        std::fs::remove_file(options.path).unwrap();
    }

    #[test]
    fn clicking_a_row_background_cycles_that_row() {
        let mut master = row(Setting::Master, "Master", &["100", "0"], Some(0));
        master.parent = 10;
        master.button = 11;
        master.text = 12;
        let mut sfx = row(Setting::Sfx, "SFX", &["100", "0"], Some(0));
        sfx.parent = 20;
        sfx.button = 21;
        sfx.text = 22;
        let mut options = options(vec![master, sfx]);
        assert!(options.cycle_element(20, true).unwrap());
        assert_eq!(options.rows[0].current, Some(0));
        assert_eq!(options.rows[1].current, Some(1));
        std::fs::remove_file(options.path).unwrap();
    }

    #[test]
    fn volumes_and_shake_use_game_percentages() {
        let options = options(vec![
            row(Setting::Master, "Master", &["100", "0", "50"], Some(2)),
            row(Setting::Music, "Music", &["100", "0", "25"], Some(2)),
            row(Setting::Sfx, "SFX", &["100", "0", "75"], Some(2)),
            row(Setting::Shake, "Shake", &["100", "0", "50"], Some(2)),
        ]);
        assert_eq!(options.volumes().master, 50.0);
        assert_eq!(options.volumes().music, 25.0);
        assert_eq!(options.volumes().effects, 75.0);
        assert_eq!(options.shake(), 0.5);
    }

    #[test]
    fn show_wins_reads_and_persists_its_option() {
        let mut options = options(vec![row(Setting::ShowWins, "Show Wins", &["OFF", "ON"], Some(0))]);
        assert!(!options.show_wins());
        options.cycle(Setting::ShowWins, true).unwrap();
        assert!(options.show_wins());
        std::fs::remove_file(options.path).unwrap();
    }

    #[test]
    fn game_preferences_keep_network_indices() {
        let options = options(vec![
            row(Setting::Hp, "HP", &["100", "200"], Some(1)),
            row(Setting::WeaponsSpawn, "weaponSpawns", &["Normal", "Often"], Some(1)),
        ]);
        let preferences = options.preferences();
        assert_eq!(preferences.get("HP"), Some(&1));
        assert_eq!(preferences.get("weaponSpawns"), Some(&1));
        options.save().unwrap();
        std::fs::remove_file(options.path).unwrap();
    }
}
