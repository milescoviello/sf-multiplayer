use std::error::Error;
use std::path::{Path, PathBuf};

use crate::options::config_base;

#[derive(Clone, Debug)]
pub struct WeaponChoices {
    path: PathBuf,
}

impl Default for WeaponChoices {
    fn default() -> Self {
        Self { path: default_path() }
    }
}

impl WeaponChoices {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> Result<String, Box<dyn Error>> {
        read(&self.path)
    }

    pub fn save(&self, text: &str) -> Result<(), Box<dyn Error>> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.path, text)?;
        Ok(())
    }
}

fn default_path() -> PathBuf {
    std::env::var_os("SF_CLIENT_WEAPONS")
        .map(Into::into)
        .or_else(|| config_base().map(|base| base.join("sf-client/weapons.json")))
        .unwrap_or_else(|| PathBuf::from("weapons.json"))
}

fn read(path: &Path) -> Result<String, Box<dyn Error>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::WeaponChoices;

    #[test]
    fn choices_are_loaded_and_saved_as_text() {
        let path = std::env::temp_dir().join(format!("sf-weapons-{}.json", fastrand::u64(..)));
        let choices = WeaponChoices::at(PathBuf::from(&path));
        assert_eq!(choices.load().unwrap(), "");
        choices.save("{\"Actives\":[true,false]}").unwrap();
        assert_eq!(choices.load().unwrap(), "{\"Actives\":[true,false]}");
        std::fs::remove_file(path).unwrap();
    }
}
