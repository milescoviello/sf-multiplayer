use std::error::Error;
use std::path::{Path, PathBuf};

use sf_game::{NonStaticOptions, OptionsHolder, Preferences, Resolution, WorkshopMapsLoader};

use crate::audio_manager::Volumes;

#[derive(Clone, Debug)]
pub struct Options {
    pub holder: OptionsHolder,
    pub applied: Option<NonStaticOptions>,
    pub target_frame_rate: u32,
    resolutions: Vec<Resolution>,
    path: PathBuf,
    saved: Preferences,
}

impl Default for Options {
    fn default() -> Self {
        Self::new(default_path(), vec![])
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

fn read(path: &Path) -> Result<Preferences, Box<dyn Error>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::new()),
        Err(error) => Err(error.into()),
    }
}

impl Options {
    pub fn new(path: PathBuf, resolutions: Vec<Resolution>) -> Self {
        Self {
            holder: OptionsHolder::default(),
            applied: None,
            target_frame_rate: 0,
            resolutions,
            path,
            saved: Preferences::new(),
        }
    }

    pub fn of_the_monitor(resolutions: Vec<Resolution>) -> Self {
        Self::new(default_path(), resolutions)
    }

    pub fn resolutions(&self) -> &[Resolution] {
        &self.resolutions
    }

    pub fn folder(&self) -> PathBuf {
        self.path.parent().map_or_else(PathBuf::new, Path::to_path_buf)
    }

    pub fn levels(&self) -> std::io::Result<WorkshopMapsLoader> {
        WorkshopMapsLoader::awake(self.folder().join("CustomLevels"), self.folder().join("workshop"))
    }

    pub fn load(&mut self) -> Result<Preferences, Box<dyn Error>> {
        self.saved = read(&self.path)?;
        Ok(self.saved.clone())
    }

    pub fn save(&mut self, preferences: &Preferences) -> Result<(), Box<dyn Error>> {
        if self.saved == *preferences {
            return Ok(());
        }
        self.saved.clone_from(preferences);
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.path, serde_json::to_string_pretty(preferences)?)?;
        Ok(())
    }

    pub fn check(&mut self, preferences: &mut Preferences, played: Option<&mut OptionsHolder>) {
        let holder = played.unwrap_or(&mut self.holder);
        self.applied = holder.check_options(preferences, &self.resolutions, &mut None);
        let chosen = self.applied.and_then(|applied| applied.target_frame_rate);
        self.target_frame_rate = chosen.unwrap_or(self.target_frame_rate);
        self.holder = *holder;
    }

    pub fn lift_the_limits(&mut self) {
        self.target_frame_rate = 0;
        if let Some(applied) = &mut self.applied {
            applied.vsync_count = 0;
        }
    }

    pub fn volumes(&self) -> Volumes {
        let OptionsHolder { master_volume, music_volume, sfx_volume, .. } = self.holder;
        Volumes { master: master_volume as f32, music: music_volume as f32, effects: sfx_volume as f32 }
    }

    pub fn shake(&self) -> f32 {
        self.holder.shake as f32 / 100.0
    }
}

#[cfg(test)]
mod tests {
    use sf_game::{OptionsHolder, Preferences, Resolution};

    use super::Options;

    fn options() -> Options {
        let path = std::env::temp_dir().join(format!("sf-options-{}-{}", std::process::id(), fastrand::u64(..)));
        let resolution = |width, height| Resolution { width, height, refresh_rate: 60 };
        Options::new(path, vec![resolution(1280, 720), resolution(800, 600)])
    }

    #[test]
    fn what_was_saved_is_there_the_next_time() {
        let mut options = options();
        assert_eq!(options.load().unwrap(), Preferences::new());
        let saved = Preferences::from([("Master".into(), 3), ("Key:Jump".into(), 32)]);
        options.save(&saved).unwrap();
        assert_eq!(options.load().unwrap(), saved);
        std::fs::remove_file(&options.path).unwrap();
        options.save(&saved).unwrap();
        assert!(!options.path.exists());
        options.save(&Preferences::new()).unwrap();
        std::fs::remove_file(options.path).unwrap();
    }

    #[test]
    fn a_first_start_takes_the_widest_screen_and_no_limit() {
        let (mut options, mut preferences) = (options(), Preferences::new());
        let mut played = OptionsHolder::default();
        options.check(&mut preferences, Some(&mut played));
        assert_eq!(options.applied.unwrap().resolution.width, 1280);
        assert_eq!((options.target_frame_rate, preferences["Resolution"]), (0, 1));
        preferences.extend([("Framerate".into(), 2), ("Master".into(), 6)]);
        options.check(&mut preferences, Some(&mut played));
        assert_eq!((options.target_frame_rate, options.volumes().master, played.master_volume), (120, 50.0, 50));
    }
}
