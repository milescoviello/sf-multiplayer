use std::error::Error;
use std::io::ErrorKind;
use std::path::PathBuf;

use sf_game::{Game, MapSelectionHandler, MapSelectionMenu};

use crate::options::config_base;

#[derive(Clone, Debug)]
pub enum SavedChoices {
    File(PathBuf),
    Memory(String),
}

fn in_the_settings(variable: &str, name: &str) -> SavedChoices {
    let chosen = std::env::var_os(variable).map(Into::into);
    let usual = || config_base().map(|base| base.join("sf-client").join(name));
    SavedChoices::File(chosen.or_else(usual).unwrap_or_else(|| PathBuf::from(name)))
}

impl SavedChoices {
    pub fn of_weapons_and_maps() -> [Self; 2] {
        [in_the_settings("SF_CLIENT_WEAPONS", "weapons.json"), in_the_settings("SF_CLIENT_MAPS", "maps.json")]
    }

    /// The first start of the game saves its choices, and only later ones color the rows by them. What is compared with
    /// the game was recorded on a later one, and no level was saved yet on the first.
    pub fn of_a_first_start(game: &Game) -> Result<[Self; 2], String> {
        let (categories, menu) = (&game.files.pack.map_categories, MapSelectionMenu::default());
        let maps = MapSelectionHandler::start("", categories, menu, &game.level_selection, &[])?;
        let saves = [game.weapon_selection_handler.saves.clone(), maps.saves];
        Ok(saves.map(|saves| Self::Memory(saves.unwrap_or_default())))
    }

    pub fn load(&self) -> Result<String, Box<dyn Error>> {
        match self {
            Self::Memory(text) => Ok(text.clone()),
            Self::File(path) => match std::fs::read_to_string(path) {
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
                read => Ok(read?),
            },
        }
    }

    pub fn save(&mut self, choices: String) -> Result<(), Box<dyn Error>> {
        match self {
            Self::Memory(text) => *text = choices,
            Self::File(path) => {
                if let Some(folder) = path.parent() {
                    std::fs::create_dir_all(folder)?;
                }
                std::fs::write(path, choices)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::SavedChoices;

    #[test]
    fn choices_are_loaded_as_they_were_saved() {
        let folder = std::env::temp_dir().join(format!("sf-choices-{}", fastrand::u64(..)));
        for mut choices in [SavedChoices::File(folder.join("weapons.json")), SavedChoices::Memory(String::new())] {
            assert_eq!(choices.load().unwrap(), "");
            choices.save("{\"Actives\":[true,false]}".into()).unwrap();
            assert_eq!(choices.load().unwrap(), "{\"Actives\":[true,false]}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
