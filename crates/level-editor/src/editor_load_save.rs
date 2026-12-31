use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct EditorLoadSave {
    pub loaded_level_path: String,
    pub has_been_touched: bool,
    pub save_path: PathBuf,
    pub published_file_id: u64,
}

impl EditorLoadSave {
    pub fn new(save_path: PathBuf) -> Self {
        Self { loaded_level_path: String::new(), has_been_touched: false, save_path, published_file_id: 0 }
    }

    pub fn check_if_overwrite_level(&self, level_name: &str) -> bool {
        level_name != "temp" && self.save_path.join(level_name).is_dir() && self.loaded_level_path != level_name
    }

    pub fn check_if_publish_new(&self) -> bool {
        self.published_file_id != 0
    }

    pub fn delete_level(&self, level_name: &str) -> std::io::Result<()> {
        std::fs::remove_dir_all(self.save_path.join(level_name))
    }

    pub fn check_workshop_folder(&self) -> std::io::Result<()> {
        if !self.save_path.is_dir() {
            std::fs::create_dir_all(&self.save_path)?;
        }
        Ok(())
    }

    pub fn set_has_been_touched(&mut self, touched: bool) {
        self.has_been_touched = touched;
    }

    pub fn current_loaded_map(&self) -> &str {
        &self.loaded_level_path
    }

    pub fn has_been_touched(&self) -> bool {
        self.has_been_touched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("sf-editor-load-save-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn overwrite_checks_only_existing_other_levels() {
        let save = temp_dir("overwrite");
        std::fs::create_dir_all(save.join("existing")).expect("level directory");
        let mut state = EditorLoadSave::new(save.clone());
        state.loaded_level_path = "other".into();
        assert!(state.check_if_overwrite_level("existing"));
        assert!(!state.check_if_overwrite_level("temp"));
        assert!(!state.check_if_overwrite_level("missing"));
        state.loaded_level_path = "existing".into();
        assert!(!state.check_if_overwrite_level("existing"));
        std::fs::remove_dir_all(save).expect("temporary directory");
    }

    #[test]
    fn folders_deletion_and_state_follow_the_filesystem() {
        let save = temp_dir("filesystem");
        let mut state = EditorLoadSave::new(save.clone());
        state.check_workshop_folder().expect("save folder");
        assert!(save.is_dir());
        state.set_has_been_touched(true);
        assert!(state.has_been_touched());
        assert_eq!(state.current_loaded_map(), "");
        state.published_file_id = 42;
        assert!(state.check_if_publish_new());
        let level = save.join("level");
        std::fs::create_dir_all(&level).expect("level directory");
        state.delete_level("level").expect("delete level");
        assert!(!level.exists());
        assert!(state.delete_level("missing").is_err());
        std::fs::remove_dir_all(save).expect("temporary directory");
    }
}
