const MAX_UPDATE_INDEX: i32 = 5;

#[derive(Clone, Copy, Debug)]
pub struct UpdateIndexHandler {
    update_index: i32,
    pub frame_update_index: i32,
    pub frame_update_index_fixed: i32,
}

impl Default for UpdateIndexHandler {
    fn default() -> Self {
        Self { update_index: -1, frame_update_index: 0, frame_update_index_fixed: 0 }
    }
}

fn increment(index: i32) -> i32 {
    if index + 1 >= MAX_UPDATE_INDEX { 0 } else { index + 1 }
}

impl UpdateIndexHandler {
    pub fn awake(&mut self) {
        (self.frame_update_index_fixed, self.update_index) = (0, -1);
    }

    pub fn next_update_index(&mut self) -> i32 {
        self.update_index = increment(self.update_index);
        self.update_index
    }

    pub fn update(&mut self) {
        self.frame_update_index = increment(self.frame_update_index);
    }

    pub fn fixed_update(&mut self) {
        self.frame_update_index_fixed = increment(self.frame_update_index_fixed);
    }
}
