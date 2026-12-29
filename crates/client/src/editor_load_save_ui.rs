#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveNameResultEnum {
    Ok,
    Empty,
    InvalidCharacters,
    Steam,
}

#[derive(Clone, Debug, Default)]
pub struct EditorLoadSaveUI;

impl EditorLoadSaveUI {
    pub fn new() -> Self {
        Self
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
}
