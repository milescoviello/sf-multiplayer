#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowOpen {
    #[default]
    None,
    Save,
    Load,
    Upload,
    Clear,
    GunMenu,
    Autosave,
}

#[derive(Clone, Debug, Default)]
pub struct EditorUIBase {
    current_window_open: WindowOpen,
}

impl EditorUIBase {
    #[must_use]
    pub fn validate(&mut self, asker: WindowOpen, can_use_mouse: bool) -> bool {
        if can_use_mouse {
            self.current_window_open = asker;
            return true;
        }
        self.current_window_open != WindowOpen::None && self.current_window_open == asker
    }
}
