#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveNameResultEnum {
    Ok,
    Empty,
    InvalidCharacters,
    Steam,
}

#[derive(Clone, Debug)]
pub struct EditorLoadSaveUI {
    keyboard_input_enabled: bool,
    loaded_map: String,
    save_name_input: String,
    current_loaded_level_text: String,
}

impl Default for EditorLoadSaveUI {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorLoadSaveUI {
    pub fn new() -> Self {
        Self {
            keyboard_input_enabled: true,
            loaded_map: String::new(),
            save_name_input: String::new(),
            current_loaded_level_text: "New Map".into(),
        }
    }

    pub fn on_save_input_field_select(&mut self) {
        self.keyboard_input_enabled = false;
    }

    pub fn on_save_input_field_de_select(&mut self) {
        self.keyboard_input_enabled = true;
    }

    pub fn keyboard_input_enabled(&self) -> bool {
        self.keyboard_input_enabled
    }

    pub fn set_loaded_map(&mut self, loaded_map: impl Into<String>) {
        self.loaded_map = loaded_map.into();
    }

    pub fn update_current_loaded_map(&mut self) {
        self.save_name_input = self.loaded_map.clone();
        self.current_loaded_level_text = self.loaded_map.clone();
    }

    pub fn clear_current_loaded_map(&mut self) {
        self.save_name_input.clear();
        self.current_loaded_level_text = "New Map".into();
    }

    pub fn validate_level_name(&self, level_name: &str) -> SaveNameResultEnum {
        if level_name.is_empty() {
            return SaveNameResultEnum::Empty;
        }
        if level_name
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        {
            return SaveNameResultEnum::InvalidCharacters;
        }
        SaveNameResultEnum::Ok
    }

    pub fn get_error_message(&self, error: SaveNameResultEnum) -> String {
        match error {
            SaveNameResultEnum::Ok => String::new(),
            SaveNameResultEnum::Empty => "Name Is Empty!".into(),
            SaveNameResultEnum::InvalidCharacters => "Name Contains Invalid Characters!".into(),
            SaveNameResultEnum::Steam => "Steam Is Not Initialized!".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_and_messages_match_the_game() {
        let ui = EditorLoadSaveUI::new();
        assert_eq!(ui.validate_level_name(""), SaveNameResultEnum::Empty);
        assert_eq!(ui.get_error_message(SaveNameResultEnum::Empty), "Name Is Empty!");
        for invalid in ['<', '>', ':', '"', '/', '\\', '|', '?', '*', '\n'] {
            let name = format!("bad{invalid}name");
            assert_eq!(ui.validate_level_name(&name), SaveNameResultEnum::InvalidCharacters);
            assert_eq!(
                ui.get_error_message(SaveNameResultEnum::InvalidCharacters),
                "Name Contains Invalid Characters!"
            );
        }
        assert_eq!(ui.validate_level_name("My Map"), SaveNameResultEnum::Ok);
        assert_eq!(ui.get_error_message(SaveNameResultEnum::Ok), "");
        assert_eq!(ui.get_error_message(SaveNameResultEnum::Steam), "Steam Is Not Initialized!");
    }

    #[test]
    fn input_and_loaded_map_state_follow_the_game() {
        let mut ui = EditorLoadSaveUI::new();
        assert!(ui.keyboard_input_enabled());
        ui.on_save_input_field_select();
        assert!(!ui.keyboard_input_enabled());
        ui.on_save_input_field_de_select();
        assert!(ui.keyboard_input_enabled());

        ui.set_loaded_map("Castle");
        ui.update_current_loaded_map();
        assert_eq!(ui.save_name_input, "Castle");
        assert_eq!(ui.current_loaded_level_text, "Castle");
        ui.clear_current_loaded_map();
        assert_eq!(ui.save_name_input, "");
        assert_eq!(ui.current_loaded_level_text, "New Map");
    }
}
