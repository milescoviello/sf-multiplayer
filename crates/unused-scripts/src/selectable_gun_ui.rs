#[derive(Clone, Copy, Debug, Default)]
pub struct SelectableGunUI {
    current_index: i32,
}

impl SelectableGunUI {
    pub fn current_index(self) -> i32 {
        self.current_index
    }

    pub fn set_current_index(&mut self, index: i32) {
        self.current_index = index;
    }
}
